#![allow(dead_code)]

use fightworld_protocol::{Appearance, Character, ClassId, Gender};
use fightworld_server::App;
use fightworld_server::config::Config;
use fightworld_server::worlds::Worlds;

pub struct TestServer {
    pub http: String,
    pub ws: String,
    pub worlds: Worlds,
}

pub async fn start(config: Config) -> TestServer {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let App { router, worlds } = fightworld_server::build(config).await.unwrap();
    let service = router.into_make_service_with_connect_info::<std::net::SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
    TestServer { http: format!("http://{addr}"), ws: format!("ws://{addr}/ws"), worlds }
}

/// An HTTP client that reports redirects instead of following them.
pub fn client() -> reqwest::Client {
    reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap()
}

/// The `name=value` pair of a cookie set by a response.
pub fn cookie_from(response: &reqwest::Response, name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|value| value.split(';').next())
        .find(|pair| pair.starts_with(&prefix))
        .map(str::to_string)
}

pub async fn dev_login(server: &TestServer, name: &str) -> String {
    let response = client()
        .post(format!("{}/auth/dev", server.http))
        .json(&serde_json::json!({ "name": name }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 204);
    cookie_from(&response, "fw_session").expect("session cookie")
}

/// Asks for a guest account, as if from `forwarded_for` when given.
pub async fn guest_login(server: &TestServer, forwarded_for: Option<&str>) -> reqwest::Response {
    let mut request = client().post(format!("{}/auth/guest", server.http));
    if let Some(address) = forwarded_for {
        request = request.header("x-forwarded-for", address);
    }
    request.send().await.unwrap()
}

pub fn character(name: &str, class: ClassId) -> Character {
    Character {
        name: name.to_string(),
        gender: Gender::They,
        appearance: Appearance { class, color_scheme: 0, show_headgear: true, show_back: true },
    }
}

pub async fn save_character(server: &TestServer, cookie: &str, character: &Character) -> reqwest::Response {
    client()
        .put(format!("{}/api/character", server.http))
        .header("cookie", cookie)
        .json(character)
        .send()
        .await
        .unwrap()
}
