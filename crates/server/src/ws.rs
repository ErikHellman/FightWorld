use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use fightworld_game::world::MoveInput;
use fightworld_protocol::{Character, ClientMsg, decode};
use futures_util::stream::SplitStream;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::{mpsc, oneshot};

use crate::AppState;
use crate::auth::{FOREIGN_ORIGIN, current_account, origin_allowed};
use crate::game_loop::{Command, OUT_QUEUE};

const MAX_FRAME_BYTES: usize = 1024;

/// The game socket. The session cookie says who is connecting, and the stored
/// character says what they play, so nothing is asked of the client.
pub async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>, headers: HeaderMap) -> Response {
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
    ws.max_message_size(MAX_FRAME_BYTES).on_upgrade(move |socket| handle_socket(socket, state, account.id, character))
}

async fn handle_socket(socket: WebSocket, state: AppState, account_id: i64, character: Character) {
    let (mut sink, mut stream) = socket.split();

    let (out_tx, mut out_rx) = mpsc::channel::<Vec<u8>>(OUT_QUEUE);
    let (reply_tx, reply_rx) = oneshot::channel();
    if state.game.send(Command::Join { account_id, character, out: out_tx, reply: reply_tx }).await.is_err() {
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
        #[allow(clippy::single_match)]
        match msg {
            ClientMsg::Input { seq, move_x, move_z, aim_x, aim_z, action } => {
                let input = MoveInput { seq, move_x, move_z, aim_x, aim_z, action };
                if state.game.send(Command::Input { id, input }).await.is_err() {
                    break;
                }
            }
            _ => {}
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
