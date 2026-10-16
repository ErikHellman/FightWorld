use std::collections::HashMap;
use std::net::SocketAddr;

use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse, Redirect, Response};
use axum::routing::{any, get, post};
use axum::{Extension, Json, Router};
use fightworld_game::world::clean_name;
use fightworld_protocol::ProviderInfo;
use serde::Deserialize;
use serde_json::json;

use crate::AppState;
use crate::game_loop::Command;
use crate::guest::client_ip;
use crate::oauth::Provider;
use crate::secrets::{pkce_challenge, random_token};
use crate::store::{Account, GUEST_PROVIDER, SESSION_SECONDS, StoreError};

pub const SESSION_COOKIE: &str = "fw_session";
/// Holds `<state>.<pkce verifier>` between the redirect to the provider and its callback.
const OAUTH_COOKIE: &str = "fw_oauth";
const OAUTH_SECONDS: i64 = 600;

/// With the dev login or guest play off, its path answers 404 to anything, like a route that
/// was never there.
pub fn routes(dev_login_enabled: bool, guest_play: bool) -> Router<AppState> {
    let not_found = || any(|| async { StatusCode::NOT_FOUND });
    let router = if dev_login_enabled {
        Router::new().route("/auth/dev", post(dev_login))
    } else {
        Router::new().route("/auth/dev", not_found())
    };
    let router = if guest_play {
        router.route("/auth/guest", post(guest_login))
    } else {
        router.route("/auth/guest", not_found())
    };
    router
        .route("/auth/providers", get(providers))
        .route("/auth/logout", post(logout))
        .route("/auth/{provider}/login", get(login))
        .route("/auth/{provider}/callback", get(callback))
}

/// The value of a cookie in the request, if present.
pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_string())
}

fn cookie(state: &AppState, name: &str, value: &str, path: &str, max_age: i64) -> String {
    let secure = if state.secure_cookies { "; Secure" } else { "" };
    format!("{name}={value}; Path={path}; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}")
}

pub const FOREIGN_ORIGIN: &str = "This request did not come from the game's own page.";

fn is_local_origin(origin: &str) -> bool {
    ["http://localhost", "http://127.0.0.1"].iter().any(|base| {
        origin.strip_prefix(base).is_some_and(|rest| {
            rest.is_empty()
                || rest
                    .strip_prefix(':')
                    .is_some_and(|port| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()))
        })
    })
}

/// Whether the page making a request is the game itself. Browsers send `Origin` on WebSocket
/// handshakes and on every request that changes something, so a page elsewhere, even on a
/// sibling subdomain that shares our cookies, is refused. Requests without `Origin` come from
/// non-browser clients, which hold no one else's cookies. With the dev login on, any local
/// port is accepted so the Vite dev server works.
pub fn origin_allowed(state: &AppState, headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else { return true };
    let Ok(origin) = origin.to_str() else { return false };
    origin.eq_ignore_ascii_case(&state.public_url) || (state.dev_login && is_local_origin(origin))
}

/// The account the request's session cookie belongs to.
pub async fn current_account(state: &AppState, headers: &HeaderMap) -> Result<Option<Account>, StoreError> {
    match cookie_value(headers, SESSION_COOKIE) {
        Some(token) => state.store.account_for_session(&token).await,
        None => Ok(None),
    }
}

async fn providers(State(state): State<AppState>) -> Json<Vec<ProviderInfo>> {
    let mut list: Vec<ProviderInfo> =
        state.providers.iter().map(|p| ProviderInfo { id: p.id.clone(), name: p.name.clone() }).collect();
    if state.guest_play {
        list.push(ProviderInfo { id: GUEST_PROVIDER.into(), name: "Play as guest".into() });
    }
    if state.dev_login {
        list.push(ProviderInfo { id: "dev".into(), name: "Dev login".into() });
    }
    Json(list)
}

/// Creates a session and returns the Set-Cookie value for it.
async fn start_session(
    state: &AppState,
    provider: &str,
    subject: &str,
    display_name: &str,
) -> Result<String, StoreError> {
    let account = state.store.upsert_account(provider, subject, display_name).await?;
    new_session(state, account.id).await
}

/// Creates a session for an account and returns the Set-Cookie value for it.
async fn new_session(state: &AppState, account_id: i64) -> Result<String, StoreError> {
    let token = state.store.create_session(account_id).await?;
    Ok(cookie(state, SESSION_COOKIE, &token, "/", SESSION_SECONDS))
}

#[derive(Deserialize)]
struct DevLogin {
    name: String,
}

async fn dev_login(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<DevLogin>) -> Response {
    if !origin_allowed(&state, &headers) {
        return (StatusCode::FORBIDDEN, FOREIGN_ORIGIN).into_response();
    }
    let name = clean_name(&body.name);
    if name.is_empty() {
        return (StatusCode::BAD_REQUEST, "A name is required.").into_response();
    }
    match start_session(&state, "dev", &name.to_lowercase(), &name).await {
        Ok(session) => (StatusCode::NO_CONTENT, [(header::SET_COOKIE, session)]).into_response(),
        Err(error) => {
            tracing::error!("dev login failed: {error:?}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// Starts a new guest account, as many as `Config::guests_per_hour` per address.
async fn guest_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Response {
    if !origin_allowed(&state, &headers) {
        return (StatusCode::FORBIDDEN, Json(json!({ "error": FOREIGN_ORIGIN }))).into_response();
    }
    let address = client_ip(state.client_ip_header.as_deref(), &headers, peer.map(|Extension(ConnectInfo(a))| a));
    if !state.guest_limiter.allow(address) {
        let error = "Too many guests have started from your network lately. Try again in an hour, or sign in.";
        return (StatusCode::TOO_MANY_REQUESTS, Json(json!({ "error": error }))).into_response();
    }
    let account = match state.store.upsert_account(GUEST_PROVIDER, &random_token(), "Guest").await {
        Ok(account) => account,
        Err(error) => {
            tracing::error!("guest sign-up failed: {error:?}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    tracing::info!(target: "telemetry", event = "guest_created", account = account.id);
    match new_session(&state, account.id).await {
        Ok(session) => (StatusCode::NO_CONTENT, [(header::SET_COOKIE, session)]).into_response(),
        Err(error) => {
            tracing::error!("guest session failed: {error:?}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !origin_allowed(&state, &headers) {
        return (StatusCode::FORBIDDEN, FOREIGN_ORIGIN).into_response();
    }
    // Signing out also leaves the world: a connection must not outlive its session.
    if let Ok(Some(account)) = current_account(&state, &headers).await {
        let kick = || Command::Kick { account_id: account.id, reason: "You signed out.", forfeit: true };
        state.worlds.send_all(kick).await;
    }
    if let Some(token) = cookie_value(&headers, SESSION_COOKIE)
        && let Err(error) = state.store.delete_session(&token).await
    {
        tracing::error!("logout failed: {error:?}");
    }
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie(&state, SESSION_COOKIE, "", "/", 0))]).into_response()
}

fn find_provider<'a>(state: &'a AppState, id: &str) -> Option<&'a Provider> {
    state.providers.iter().find(|p| p.id == id)
}

fn redirect_uri(state: &AppState, provider: &Provider) -> String {
    format!("{}/auth/{}/callback", state.public_url, provider.id)
}

async fn login(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let Some(provider) = find_provider(&state, &id) else { return StatusCode::NOT_FOUND.into_response() };
    let (oauth_state, verifier) = (random_token(), random_token());
    let url = provider.authorize_url(&redirect_uri(&state, provider), &oauth_state, &pkce_challenge(&verifier));
    let pending = cookie(&state, OAUTH_COOKIE, &format!("{oauth_state}.{verifier}"), "/auth", OAUTH_SECONDS);
    ([(header::SET_COOKIE, pending)], Redirect::to(&url)).into_response()
}

async fn callback(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let Some(provider) = find_provider(&state, &id) else { return StatusCode::NOT_FOUND.into_response() };
    // Whatever happens, the pending sign-in is over.
    let clear = cookie(&state, OAUTH_COOKIE, "", "/auth", 0);
    let fail = |code: &str| {
        ([(header::SET_COOKIE, clear.clone())], Redirect::to(&format!("/?auth_error={code}"))).into_response()
    };

    if params.contains_key("error") {
        return fail("denied");
    }
    let (Some(code), Some(returned_state)) = (params.get("code"), params.get("state")) else { return fail("state") };
    let Some(pending) = cookie_value(&headers, OAUTH_COOKIE) else { return fail("state") };
    let Some((expected_state, verifier)) = pending.split_once('.') else { return fail("state") };
    if expected_state != returned_state {
        return fail("state");
    }

    let identity = match provider.identify(&state.http, code, &redirect_uri(&state, provider), verifier).await {
        Ok(identity) => identity,
        Err(error) => {
            tracing::warn!("sign-in with {} failed: {error}", provider.id);
            return fail("provider");
        }
    };
    let display_name = match clean_name(&identity.display_name) {
        name if name.is_empty() => "Adventurer".to_string(),
        name => name,
    };
    // A guest signing in keeps their character: the identity takes over the guest account, unless
    // it already has an account of its own, which they are then signed in to instead.
    let guest = match current_account(&state, &headers).await {
        Ok(Some(account)) if account.provider == GUEST_PROVIDER => Some(account),
        _ => None,
    };
    let mut landing = "/";
    let session = match &guest {
        Some(guest) => match state.store.claim_guest(guest.id, &provider.id, &identity.subject, &display_name).await {
            Ok(Some(account)) => {
                tracing::info!(target: "telemetry", event = "guest_linked", account = account.id);
                landing = "/?auth_notice=linked";
                new_session(&state, account.id).await
            }
            Ok(None) => {
                landing = "/?auth_notice=existing";
                start_session(&state, &provider.id, &identity.subject, &display_name).await
            }
            Err(error) => Err(error),
        },
        None => start_session(&state, &provider.id, &identity.subject, &display_name).await,
    };
    match session {
        Ok(session) => {
            // The guest session is replaced by the new cookie; it must not live on in the store.
            if guest.is_some()
                && let Some(token) = cookie_value(&headers, SESSION_COOKIE)
                && let Err(error) = state.store.delete_session(&token).await
            {
                tracing::error!("could not end the guest session: {error:?}");
            }
            (AppendHeaders([(header::SET_COOKIE, session), (header::SET_COOKIE, clear)]), Redirect::to(landing))
                .into_response()
        }
        Err(error) => {
            tracing::error!("could not start a session: {error:?}");
            fail("server")
        }
    }
}
