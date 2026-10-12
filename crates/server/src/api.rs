use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::{Json, Router};
use fightworld_game::world::clean_name;
use fightworld_protocol::{COLOR_SCHEMES, Character, Me, WorldInfo};
use serde_json::json;

use crate::AppState;
use crate::auth::{FOREIGN_ORIGIN, current_account, origin_allowed};
use crate::game_loop::Command;
use crate::store::{Account, StoreError};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/me", get(me))
        .route("/api/character", put(save_character))
        .route("/api/worlds", get(worlds))
}

/// An error the client can show: a status and a sentence.
struct ApiError(StatusCode, &'static str);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<StoreError> for ApiError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::NameTaken => ApiError(StatusCode::CONFLICT, "That name is taken."),
            StoreError::Backend(detail) => {
                tracing::error!("store error: {detail}");
                ApiError(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on the server.")
            }
        }
    }
}

async fn require_account(state: &AppState, headers: &HeaderMap) -> Result<Account, ApiError> {
    current_account(state, headers).await?.ok_or(ApiError(StatusCode::UNAUTHORIZED, "Sign in first."))
}

/// Cleans the name and checks the look. The returned character is safe to store.
pub fn validate_character(mut character: Character) -> Result<Character, &'static str> {
    character.name = clean_name(&character.name);
    if character.name.chars().count() < 2 {
        return Err("Names need at least 2 characters.");
    }
    if character.appearance.color_scheme >= COLOR_SCHEMES {
        return Err("Unknown colour scheme.");
    }
    Ok(character)
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Me>, ApiError> {
    let account = require_account(&state, &headers).await?;
    let character = state.store.character(account.id).await?;
    Ok(Json(Me { display_name: account.display_name, provider: account.provider, character }))
}

/// The worlds and how full they are. Open to anyone: the lobby asks before choosing, and a
/// client waiting out a restart asks to learn when the server is back.
async fn worlds(State(state): State<AppState>) -> Json<Vec<WorldInfo>> {
    Json(state.worlds.list())
}

async fn save_character(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(character): Json<Character>,
) -> Result<StatusCode, ApiError> {
    if !origin_allowed(&state, &headers) {
        return Err(ApiError(StatusCode::FORBIDDEN, FOREIGN_ORIGIN));
    }
    let account = require_account(&state, &headers).await?;
    let character = validate_character(character).map_err(|reason| ApiError(StatusCode::BAD_REQUEST, reason))?;
    state.store.save_character(account.id, &character).await?;
    // A character already in a world is the old one; it has to come back in as the new one.
    // Every world forgets the old one, wherever it was.
    let kick = || Command::Kick {
        account_id: account.id,
        reason: "Your character changed. Enter the world again.",
        forfeit: false,
    };
    state.worlds.send_all(kick).await;
    Ok(StatusCode::NO_CONTENT)
}
