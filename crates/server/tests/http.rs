mod common;

use fightworld_server::config::Config;

#[tokio::test]
async fn healthz_returns_ok() {
    let server = common::start(Config::for_tests()).await;
    let response = common::client().get(format!("{}/healthz", server.http)).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.text().await.unwrap(), "ok");
}

#[tokio::test]
async fn unknown_path_serves_index_html() {
    let dir = std::env::temp_dir().join("fightworld-http-test-index");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), "<h1>FightWorld</h1>").unwrap();
    let server = common::start(Config { static_dir: dir, ..Config::for_tests() }).await;
    let response = common::client().get(format!("{}/some/client/route", server.http)).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.text().await.unwrap(), "<h1>FightWorld</h1>");
}

#[tokio::test]
async fn an_unreachable_database_is_a_startup_error_not_a_panic() {
    let config = Config { database_url: Some("postgres://nobody@127.0.0.1:1/none".into()), ..Config::for_tests() };
    let Err(error) = fightworld_server::app(config).await else { panic!("startup must fail") };
    assert!(error.contains("database"), "{error}");
}
