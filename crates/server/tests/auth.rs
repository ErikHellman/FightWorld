mod common;

use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use common::{TestServer, client, cookie_from};
use fightworld_protocol::ProviderInfo;
use fightworld_server::config::Config;
use fightworld_server::oauth::Provider;
use fightworld_server::secrets::pkce_challenge;
use serde_json::{Value, json};

/// A stand-in identity provider: accepts the code "good-code" and records the PKCE verifier.
#[derive(Clone, Default)]
struct Mock {
    verifier: Arc<Mutex<Option<String>>>,
}

async fn mock_token(
    State(mock): State<Mock>,
    Form(form): Form<Vec<(String, String)>>,
) -> Result<Json<Value>, StatusCode> {
    let get = |key: &str| form.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    if get("client_secret").as_deref() != Some("mock-secret") {
        return Err(StatusCode::BAD_REQUEST);
    }
    *mock.verifier.lock().unwrap() = get("code_verifier");
    match get("code").as_deref() {
        Some("good-code") => Ok(Json(json!({ "access_token": "mock-access" }))),
        Some("nameless-code") => Ok(Json(json!({ "access_token": "mock-nameless" }))),
        Some("tokenless-code") => Ok(Json(json!({ "token_type": "bearer" }))),
        _ => Err(StatusCode::BAD_REQUEST),
    }
}

async fn mock_userinfo(headers: axum::http::HeaderMap) -> Result<Json<Value>, StatusCode> {
    match headers.get("authorization").and_then(|v| v.to_str().ok()) {
        Some("Bearer mock-access") => Ok(Json(json!({ "id": 4242, "name": null, "login": "ada-l" }))),
        // A provider answer that does not say who the user is.
        Some("Bearer mock-nameless") => Ok(Json(json!({ "login": "ghost" }))),
        _ => Err(StatusCode::UNAUTHORIZED),
    }
}

async fn start_with_mock() -> (TestServer, Mock) {
    let mock = Mock::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router =
        Router::new().route("/token", post(mock_token)).route("/userinfo", get(mock_userinfo)).with_state(mock.clone());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

    let provider = Provider {
        id: "mock".into(),
        name: "Mock".into(),
        client_id: "mock-client".into(),
        client_secret: "mock-secret".into(),
        auth_url: format!("{base}/authorize"),
        token_url: format!("{base}/token"),
        userinfo_url: format!("{base}/userinfo"),
        scope: "profile".into(),
        subject_field: "id".into(),
        name_fields: vec!["name".into(), "login".into()],
    };
    let server = common::start(Config { providers: vec![provider], dev_login: false, ..Config::for_tests() }).await;
    (server, mock)
}

/// Starts a sign-in and returns (state, code_challenge, oauth cookie).
async fn begin_login(server: &TestServer) -> (String, String, String) {
    let response = client().get(format!("{}/auth/mock/login", server.http)).send().await.unwrap();
    assert_eq!(response.status(), 303);
    let location = reqwest::Url::parse(response.headers()["location"].to_str().unwrap()).unwrap();
    let param = |key: &str| location.query_pairs().find(|(k, _)| k == key).map(|(_, v)| v.to_string()).unwrap();
    assert!(location.as_str().contains("/authorize?"));
    assert_eq!(param("client_id"), "mock-client");
    assert_eq!(param("redirect_uri"), "http://localhost:8080/auth/mock/callback");
    assert_eq!(param("code_challenge_method"), "S256");
    let set_cookie = response.headers()["set-cookie"].to_str().unwrap().to_string();
    assert!(set_cookie.contains("HttpOnly") && set_cookie.contains("SameSite=Lax"));
    (param("state"), param("code_challenge"), cookie_from(&response, "fw_oauth").unwrap())
}

async fn callback(server: &TestServer, query: &str, cookie: Option<&str>) -> reqwest::Response {
    let mut request = client().get(format!("{}/auth/mock/callback?{query}", server.http));
    if let Some(cookie) = cookie {
        request = request.header("cookie", cookie);
    }
    request.send().await.unwrap()
}

fn location(response: &reqwest::Response) -> &str {
    response.headers()["location"].to_str().unwrap()
}

async fn me(server: &TestServer, cookie: &str) -> reqwest::Response {
    client().get(format!("{}/api/me", server.http)).header("cookie", cookie).send().await.unwrap()
}

#[tokio::test]
async fn providers_lists_configured_ones_and_dev_only_when_enabled() {
    let (server, _) = start_with_mock().await;
    let listed: Vec<ProviderInfo> =
        client().get(format!("{}/auth/providers", server.http)).send().await.unwrap().json().await.unwrap();
    assert_eq!(listed, vec![ProviderInfo { id: "mock".into(), name: "Mock".into() }]);

    let dev = common::start(Config::for_tests()).await;
    let listed: Vec<ProviderInfo> =
        client().get(format!("{}/auth/providers", dev.http)).send().await.unwrap().json().await.unwrap();
    assert_eq!(listed, vec![ProviderInfo { id: "dev".into(), name: "Dev login".into() }]);
}

#[tokio::test]
async fn oauth_sign_in_creates_a_session() {
    let (server, mock) = start_with_mock().await;
    let (state, challenge, oauth_cookie) = begin_login(&server).await;
    let response = callback(&server, &format!("code=good-code&state={state}"), Some(&oauth_cookie)).await;
    assert_eq!(response.status(), 303);
    assert_eq!(location(&response), "/");
    let session = cookie_from(&response, "fw_session").expect("session cookie");
    let cookies: Vec<&str> = response.headers().get_all("set-cookie").iter().map(|v| v.to_str().unwrap()).collect();
    let session_cookie = cookies.iter().find(|c| c.starts_with("fw_session=")).unwrap();
    assert!(
        session_cookie.contains("HttpOnly")
            && session_cookie.contains("SameSite=Lax")
            && session_cookie.contains("Path=/;")
    );
    assert!(!session_cookie.contains("Secure"), "plain http must not set Secure");
    // The pending sign-in is over: its cookie is cleared so the callback cannot be replayed from this browser.
    let pending = cookies.iter().find(|c| c.starts_with("fw_oauth=")).expect("pending cookie is cleared");
    assert!(pending.starts_with("fw_oauth=;") && pending.contains("Max-Age=0"));

    // The verifier sent to the provider matches the challenge from the first step.
    let verifier = mock.verifier.lock().unwrap().clone().expect("verifier was sent");
    assert_eq!(pkce_challenge(&verifier), challenge);

    let body: Value = me(&server, &session).await.json().await.unwrap();
    assert_eq!(body["display_name"], "ada-l");
    assert_eq!(body["provider"], "mock");
    assert_eq!(body["character"], Value::Null);
}

#[tokio::test]
async fn signing_in_again_reaches_the_same_account() {
    let (server, _) = start_with_mock().await;
    let mut sessions = Vec::new();
    for _ in 0..2 {
        let (state, _, oauth_cookie) = begin_login(&server).await;
        let response = callback(&server, &format!("code=good-code&state={state}"), Some(&oauth_cookie)).await;
        sessions.push(cookie_from(&response, "fw_session").unwrap());
    }
    assert_ne!(sessions[0], sessions[1]);
    let saved =
        common::save_character(&server, &sessions[0], &common::character("Ada", fightworld_protocol::ClassId::Mage))
            .await;
    assert_eq!(saved.status(), 204);
    let body: Value = me(&server, &sessions[1]).await.json().await.unwrap();
    assert_eq!(body["character"]["name"], "Ada");
}

#[tokio::test]
async fn callback_rejects_a_wrong_state() {
    let (server, _) = start_with_mock().await;
    let (_, _, oauth_cookie) = begin_login(&server).await;
    let response = callback(&server, "code=good-code&state=forged", Some(&oauth_cookie)).await;
    assert_eq!(location(&response), "/?auth_error=state");
    assert!(cookie_from(&response, "fw_session").is_none());
}

#[tokio::test]
async fn callback_without_the_state_cookie_is_rejected() {
    let (server, _) = start_with_mock().await;
    let (state, _, _) = begin_login(&server).await;
    let response = callback(&server, &format!("code=good-code&state={state}"), None).await;
    assert_eq!(location(&response), "/?auth_error=state");
    assert!(cookie_from(&response, "fw_session").is_none());
}

#[tokio::test]
async fn provider_denial_creates_no_session() {
    let (server, _) = start_with_mock().await;
    let (state, _, oauth_cookie) = begin_login(&server).await;
    let response = callback(&server, &format!("error=access_denied&state={state}"), Some(&oauth_cookie)).await;
    assert_eq!(location(&response), "/?auth_error=denied");
    assert!(cookie_from(&response, "fw_session").is_none());
}

#[tokio::test]
async fn token_failure_is_reported() {
    let (server, _) = start_with_mock().await;
    let (state, _, oauth_cookie) = begin_login(&server).await;
    let response = callback(&server, &format!("code=bad-code&state={state}"), Some(&oauth_cookie)).await;
    assert_eq!(location(&response), "/?auth_error=provider");
    assert!(cookie_from(&response, "fw_session").is_none());
}

#[tokio::test]
async fn unknown_provider_is_not_found() {
    let (server, _) = start_with_mock().await;
    assert_eq!(client().get(format!("{}/auth/nope/login", server.http)).send().await.unwrap().status(), 404);
    assert_eq!(
        client().get(format!("{}/auth/nope/callback?code=x&state=y", server.http)).send().await.unwrap().status(),
        404
    );
}

#[tokio::test]
async fn dev_login_works_only_when_enabled() {
    let (disabled, _) = start_with_mock().await;
    let response =
        client().post(format!("{}/auth/dev", disabled.http)).json(&json!({ "name": "Ada" })).send().await.unwrap();
    assert_eq!(response.status(), 404);

    let enabled = common::start(Config::for_tests()).await;
    let session = common::dev_login(&enabled, "Ada").await;
    let body: Value = me(&enabled, &session).await.json().await.unwrap();
    assert_eq!(body["display_name"], "Ada");
    assert_eq!(body["provider"], "dev");
    // The same dev name is the same account, whatever its case.
    let again = common::dev_login(&enabled, "ADA").await;
    common::save_character(&enabled, &session, &common::character("Hero", fightworld_protocol::ClassId::Knight)).await;
    let body: Value = me(&enabled, &again).await.json().await.unwrap();
    assert_eq!(body["character"]["name"], "Hero");

    let empty =
        client().post(format!("{}/auth/dev", enabled.http)).json(&json!({ "name": " \t " })).send().await.unwrap();
    assert_eq!(empty.status(), 400);
}

#[tokio::test]
async fn logout_ends_the_session() {
    let server = common::start(Config::for_tests()).await;
    let session = common::dev_login(&server, "Ada").await;
    let response =
        client().post(format!("{}/auth/logout", server.http)).header("cookie", &session).send().await.unwrap();
    assert_eq!(response.status(), 204);
    assert!(response.headers()["set-cookie"].to_str().unwrap().contains("Max-Age=0"));
    assert_eq!(me(&server, &session).await.status(), 401);
}

#[tokio::test]
async fn provider_answers_without_an_identity_are_reported() {
    let (server, _) = start_with_mock().await;
    for code in ["nameless-code", "tokenless-code"] {
        let (state, _, oauth_cookie) = begin_login(&server).await;
        let response = callback(&server, &format!("code={code}&state={state}"), Some(&oauth_cookie)).await;
        assert_eq!(location(&response), "/?auth_error=provider", "{code}");
        assert!(cookie_from(&response, "fw_session").is_none());
    }
}

#[tokio::test]
async fn cookies_are_secure_when_the_site_is_https() {
    let server = common::start(Config { public_url: "https://play.example".into(), ..Config::for_tests() }).await;
    let response =
        client().post(format!("{}/auth/dev", server.http)).json(&json!({ "name": "Ada" })).send().await.unwrap();
    assert!(response.headers()["set-cookie"].to_str().unwrap().contains("; Secure"));
}

#[tokio::test]
async fn the_dev_route_does_not_exist_when_disabled() {
    let (disabled, _) = start_with_mock().await;
    let url = format!("{}/auth/dev", disabled.http);
    assert_eq!(client().post(&url).body("not json").send().await.unwrap().status(), 404);
    assert_eq!(client().post(&url).send().await.unwrap().status(), 404);
}
