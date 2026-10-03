use std::time::Duration;

use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use fightworld_game::world::MoveInput;
use fightworld_protocol::{ClientMsg, ServerMsg, decode, encode};
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::{mpsc, oneshot};

use crate::AppState;
use crate::game_loop::Command;

const MAX_FRAME_BYTES: usize = 1024;
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
/// About 3 seconds of snapshots; a client further behind than this is dropped.
const OUT_QUEUE: usize = 64;

pub async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.max_message_size(MAX_FRAME_BYTES).on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let (mut sink, mut stream) = socket.split();

    let hello = tokio::time::timeout(HELLO_TIMEOUT, next_client_msg(&mut stream)).await;
    let (name, class) = match hello {
        Ok(Some(ClientMsg::Hello { name, class })) => (name, class),
        _ => return reject(&mut sink, "expected Hello").await,
    };
    if !state.dev_login {
        return reject(&mut sink, "sign-in required").await;
    }

    let (out_tx, mut out_rx) = mpsc::channel::<Vec<u8>>(OUT_QUEUE);
    let (reply_tx, reply_rx) = oneshot::channel();
    if state.game.send(Command::Join { name, class, out: out_tx, reply: reply_tx }).await.is_err() {
        return;
    }
    let Ok(id) = reply_rx.await else { return };

    // Ends when the game loop drops this client's sender.
    let writer = tokio::spawn(async move {
        while let Some(bytes) = out_rx.recv().await {
            if sink.send(Message::Binary(bytes.into())).await.is_err() {
                break;
            }
        }
        let _ = sink.close().await;
    });

    while let Some(msg) = next_client_msg(&mut stream).await {
        match msg {
            ClientMsg::Input { seq, move_x, move_z, aim_x, aim_z } => {
                let input = MoveInput { seq, move_x, move_z, aim_x, aim_z };
                if state.game.send(Command::Input { id, input }).await.is_err() {
                    break;
                }
            }
            ClientMsg::Hello { .. } => break,
        }
    }

    let _ = state.game.send(Command::Leave { id }).await;
    let _ = writer.await;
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

async fn reject(sink: &mut SplitSink<WebSocket, Message>, reason: &str) {
    let msg = ServerMsg::Rejected { reason: reason.to_string() };
    let _ = sink.send(Message::Binary(encode(&msg).into())).await;
    let _ = sink.close().await;
}
