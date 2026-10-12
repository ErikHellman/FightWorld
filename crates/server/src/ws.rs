use std::collections::HashMap;

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use fightworld_game::world::{MoveInput, Order, Progress};
use fightworld_protocol::{Character, ClientMsg, ServerMsg, decode, encode};
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot};

use crate::AppState;
use crate::auth::{FOREIGN_ORIGIN, current_account, origin_allowed};
use crate::game_loop::{Command, Joined, OUT_QUEUE};
use crate::moderation;
use crate::progress::to_game;
use crate::store::StoredProgress;
use crate::worlds::RESTART_CLOSE_CODE;

const MAX_FRAME_BYTES: usize = 1024;
/// A chat command may follow the last one after this long; quicker ones are ignored.
const COMMAND_GAP: Duration = Duration::from_secs(1);

/// The game socket. The session cookie says who is connecting, and the stored
/// character says what they play; the client only says which world, as `?world=<id>`
/// (the first when it says nothing).
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if !origin_allowed(&state, &headers) {
        return (StatusCode::FORBIDDEN, FOREIGN_ORIGIN).into_response();
    }
    let account = match current_account(&state, &headers).await {
        Ok(Some(account)) => account,
        Ok(None) => return (StatusCode::UNAUTHORIZED, "Sign in first.").into_response(),
        Err(error) => {
            tracing::error!("session lookup failed: {error:?}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let character = match state.store.character(account.id).await {
        Ok(Some(character)) => character,
        Ok(None) => return (StatusCode::CONFLICT, "Create a character first.").into_response(),
        Err(error) => {
            tracing::error!("character lookup failed: {error:?}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let stored = match state.store.progress(account.id).await {
        Ok(stored) => stored.unwrap_or_else(StoredProgress::fresh),
        Err(error) => {
            tracing::error!("progress lookup failed: {error:?}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let ban = match state.store.ban_of(account.id).await {
        Ok(ban) => ban,
        Err(error) => {
            tracing::error!("ban lookup failed: {error:?}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    if let Some(ban) = ban {
        // Told over the socket, so the game shows it as it shows any other refusal.
        let reason = moderation::ban_message(&ban);
        return ws.on_upgrade(move |mut socket| async move {
            let _ = socket.send(Message::Binary(encode(&ServerMsg::Rejected { reason }).into())).await;
            let _ = socket.close().await;
        });
    }
    let world = match params.get("world") {
        None => Some(0),
        Some(id) => id.parse::<usize>().ok().filter(|&id| id < state.worlds.len()),
    };
    let Some(world) = world else {
        return ws.on_upgrade(|mut socket| async move {
            let reason = "There is no such world. Pick another one.".to_string();
            let _ = socket.send(Message::Binary(encode(&ServerMsg::Rejected { reason }).into())).await;
            let _ = socket.close().await;
        });
    };
    let progress = to_game(&stored, character.appearance.class);
    ws.max_message_size(MAX_FRAME_BYTES)
        .on_upgrade(move |socket| handle_socket(socket, state, world, account.id, character, progress))
}

/// Ends a connection because the server is restarting, which tells the client to come back.
async fn restart_close(sink: &mut SplitSink<WebSocket, Message>) {
    let frame = CloseFrame { code: RESTART_CLOSE_CODE, reason: "restarting".into() };
    let _ = sink.send(Message::Close(Some(frame))).await;
}

/// Turns the connection away with a reason the game shows.
async fn refuse(sink: &mut SplitSink<WebSocket, Message>, reason: String) {
    let _ = sink.send(Message::Binary(encode(&ServerMsg::Rejected { reason }).into())).await;
    let _ = sink.close().await;
}

async fn handle_socket(
    socket: WebSocket,
    state: AppState,
    world: usize,
    account_id: i64,
    character: Character,
    progress: Progress,
) {
    let _open = state.worlds.socket();
    let (mut sink, mut stream) = socket.split();
    let game = state.worlds.get(world).expect("checked on upgrade").game.clone();
    if state.worlds.draining() {
        return restart_close(&mut sink).await;
    }

    let (out_tx, mut out_rx) = mpsc::channel::<Vec<u8>>(OUT_QUEUE);
    // Answers to chat commands go straight to this player. Weak, so the writer still ends when
    // the game drops the player.
    let notices = out_tx.downgrade();
    let class = character.appearance.class;
    let name = character.name.clone();
    let (joined, level) = {
        // One connection at a time finds where its character is and enters, so no character is
        // ever in two worlds.
        let _turn = state.worlds.lock_joins().await;
        let progress = match state.worlds.release_elsewhere(world, account_id).await {
            // It left another world moments ago: what it left with may not be saved yet.
            Ok(Some(carried)) => carried,
            Ok(None) => progress,
            Err(elsewhere) => {
                let reason = format!("{name} is still in {elsewhere}. Go back there, or leave from its tavern first.");
                return refuse(&mut sink, reason).await;
            }
        };
        let level = progress.level;
        let (reply_tx, reply_rx) = oneshot::channel();
        let join = Command::Join { account_id, character, progress, out: out_tx, reply: reply_tx };
        if game.send(join).await.is_err() {
            // The world has stopped: the server is on its way down.
            return restart_close(&mut sink).await;
        }
        (reply_rx.await, level)
    };
    let conn = match joined {
        Ok(Ok(Joined { conn, .. })) => conn,
        Ok(Err(reason)) => return refuse(&mut sink, reason).await,
        Err(_) => return restart_close(&mut sink).await,
    };
    let started = Instant::now();
    tracing::info!(target: "telemetry", event = "session_start", account = account_id, level, class = class.name(), world);

    // Ends when the game loop drops this client's sender.
    let worlds = state.worlds.clone();
    let writer = tokio::spawn(async move {
        while let Some(bytes) = out_rx.recv().await {
            if sink.send(Message::Binary(bytes.into())).await.is_err() {
                break;
            }
        }
        if worlds.draining() {
            restart_close(&mut sink).await;
        }
        let _ = sink.close().await;
    });

    let mut last_command: Option<Instant> = None;
    while let Some(msg) = next_client_msg(&mut stream).await {
        if let ClientMsg::Chat { text } = &msg
            && text.trim_start().starts_with('/')
        {
            // Party chat is talk, paced by the game's chat budget, not by the command gap.
            let talk = text.trim_start().to_lowercase().starts_with("/p ");
            if !talk && last_command.is_some_and(|at| at.elapsed() < COMMAND_GAP) {
                continue;
            }
            if !talk {
                last_command = Some(Instant::now());
            }
            match moderation::run(&state, account_id, text.trim()).await {
                Some(lines) => {
                    if let Some(out) = notices.upgrade() {
                        for text in lines {
                            let _ = out.try_send(encode(&ServerMsg::Notice { text }));
                        }
                    }
                }
                None => {
                    if game.send(Command::Slash { conn, text: text.trim().to_string() }).await.is_err() {
                        break;
                    }
                }
            }
            continue;
        }
        let cmd = match msg {
            ClientMsg::Input { seq, move_x, move_z, aim_x, aim_z, action } => {
                Command::Input { conn, input: MoveInput { seq, move_x, move_z, aim_x, aim_z, action } }
            }
            ClientMsg::PickUp => Command::Order { conn, order: Order::PickUp },
            ClientMsg::Equip { slot } => Command::Order { conn, order: Order::Equip(slot) },
            ClientMsg::Unequip { slot } => Command::Order { conn, order: Order::Unequip(slot) },
            ClientMsg::DropItem { slot } => Command::Order { conn, order: Order::Drop(slot) },
            ClientMsg::UsePotion { kind } => Command::Order { conn, order: Order::UsePotion(kind) },
            ClientMsg::Buy { item } => Command::Order { conn, order: Order::Buy(item) },
            ClientMsg::Sell { slot } => Command::Order { conn, order: Order::Sell(slot) },
            ClientMsg::ChooseTalent { tier, talent } => {
                Command::Order { conn, order: Order::ChooseTalent(tier, talent) }
            }
            ClientMsg::LeaveGame => Command::Quit { conn },
            ClientMsg::Chat { text } => Command::Chat { conn, text },
        };
        if game.send(cmd).await.is_err() {
            break;
        }
    }

    let _ = game.send(Command::Leave { conn }).await;
    let _ = writer.await;
    let seconds = u32::try_from(started.elapsed().as_secs()).unwrap_or(u32::MAX);
    tracing::info!(target: "telemetry", event = "session_end", account = account_id, seconds);
    if let Err(error) = state.store.record_play(account_id, seconds, level).await {
        tracing::error!("recording the session failed: {error:?}");
    }
}

/// Next valid client message. None on close, error, or an undecodable frame.
async fn next_client_msg(stream: &mut SplitStream<WebSocket>) -> Option<ClientMsg> {
    loop {
        match stream.next().await? {
            Ok(Message::Binary(bytes)) => return decode::<ClientMsg>(&bytes).ok(),
            Ok(Message::Ping(_)) | Ok(Message::Pong(_)) => continue,
            _ => return None,
        }
    }
}
