use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use fightworld_server::{Config, app};
use tower::ServiceExt;

fn config(dir: &std::path::Path) -> Config {
    Config { static_dir: dir.to_path_buf(), dev_login: true, world_half_size: 250.0 }
}

#[tokio::test]
async fn healthz_returns_ok() {
    let dir = std::env::temp_dir().join("fightworld-http-test-a");
    std::fs::create_dir_all(&dir).unwrap();
    let res = app(&config(&dir))
        .oneshot(Request::get("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(&to_bytes(res.into_body(), 64).await.unwrap()[..], b"ok");
}

#[tokio::test]
async fn unknown_path_serves_index_html() {
    let dir = std::env::temp_dir().join("fightworld-http-test-b");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), "<h1>FightWorld</h1>").unwrap();
    let res = app(&config(&dir))
        .oneshot(Request::get("/some/client/route").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(&to_bytes(res.into_body(), 1024).await.unwrap()[..], b"<h1>FightWorld</h1>");
}
