mod common;

use common::{character, client, dev_login, save_character};
use fightworld_protocol::{Character, ClassId, Me};
use fightworld_server::config::Config;
use serde_json::Value;

async fn me(server: &common::TestServer, cookie: &str) -> Me {
    client().get(format!("{}/api/me", server.http)).header("cookie", cookie).send().await.unwrap().json().await.unwrap()
}

#[tokio::test]
async fn me_requires_a_session() {
    let server = common::start(Config::for_tests()).await;
    let response = client().get(format!("{}/api/me", server.http)).send().await.unwrap();
    assert_eq!(response.status(), 401);
    assert!(response.json::<Value>().await.unwrap()["error"].is_string());
    let forged =
        client().get(format!("{}/api/me", server.http)).header("cookie", "fw_session=forged").send().await.unwrap();
    assert_eq!(forged.status(), 401);
    let unauthorised = save_character(&server, "fw_session=forged", &character("Ada", ClassId::Mage)).await;
    assert_eq!(unauthorised.status(), 401);
}

#[tokio::test]
async fn a_character_can_be_created_and_rerolled() {
    let server = common::start(Config::for_tests()).await;
    let cookie = dev_login(&server, "ada").await;
    assert_eq!(me(&server, &cookie).await.character, None);

    let mut first = character("  Ada\u{7} ", ClassId::Mage);
    first.appearance.color_scheme = 3;
    first.appearance.show_back = false;
    assert_eq!(save_character(&server, &cookie, &first).await.status(), 204);
    let saved = me(&server, &cookie).await.character.unwrap();
    assert_eq!(saved, Character { name: "Ada".into(), ..first });

    let second = character("Grog", ClassId::Barbarian);
    assert_eq!(save_character(&server, &cookie, &second).await.status(), 204);
    assert_eq!(me(&server, &cookie).await.character, Some(second));
}

#[tokio::test]
async fn invalid_characters_are_rejected() {
    let server = common::start(Config::for_tests()).await;
    let cookie = dev_login(&server, "ada").await;
    for name in ["", "A", " \t\n ", "\u{7}\u{8}"] {
        let response = save_character(&server, &cookie, &character(name, ClassId::Mage)).await;
        assert_eq!(response.status(), 400, "name {name:?}");
        assert!(response.json::<Value>().await.unwrap()["error"].is_string());
    }
    let mut odd = character("Ada", ClassId::Mage);
    odd.appearance.color_scheme = 4;
    assert_eq!(save_character(&server, &cookie, &odd).await.status(), 400);
    assert_eq!(me(&server, &cookie).await.character, None);

    // Over-long names are shortened rather than refused.
    let long = character("Abcdefghijklmnopqrstuvwxyz", ClassId::Mage);
    assert_eq!(save_character(&server, &cookie, &long).await.status(), 204);
    assert_eq!(me(&server, &cookie).await.character.unwrap().name, "Abcdefghijklmnop");
}

#[tokio::test]
async fn names_are_unique_ignoring_case() {
    let server = common::start(Config::for_tests()).await;
    let ada = dev_login(&server, "ada").await;
    let bo = dev_login(&server, "bo").await;
    assert_eq!(save_character(&server, &ada, &character("Hero", ClassId::Knight)).await.status(), 204);
    let response = save_character(&server, &bo, &character("hERO", ClassId::Rogue)).await;
    assert_eq!(response.status(), 409);
    assert_eq!(response.json::<Value>().await.unwrap()["error"], "That name is taken.");
    assert_eq!(me(&server, &bo).await.character, None);
}

#[tokio::test]
async fn an_unknown_class_is_refused() {
    let server = common::start(Config::for_tests()).await;
    let cookie = dev_login(&server, "ada").await;
    let body = serde_json::json!({
        "name": "Ada", "gender": "She",
        "appearance": { "class": "Wizard", "color_scheme": 0, "show_headgear": true, "show_back": true }
    });
    let response = client()
        .put(format!("{}/api/character", server.http))
        .header("cookie", &cookie)
        .json(&body)
        .send()
        .await
        .unwrap();
    assert!(response.status().is_client_error());
    assert_eq!(me(&server, &cookie).await.character, None);
}

#[tokio::test]
async fn lookalike_and_invisible_names_are_refused() {
    let server = common::start(Config::for_tests()).await;
    let ada = dev_login(&server, "ada").await;
    let bo = dev_login(&server, "bo").await;
    assert_eq!(save_character(&server, &ada, &character("Hero", ClassId::Knight)).await.status(), 204);
    // A zero-width space does not make a different name.
    assert_eq!(save_character(&server, &bo, &character("Hero\u{200B}", ClassId::Rogue)).await.status(), 409);
    // Invisible characters do not count toward the minimum length.
    assert_eq!(
        save_character(&server, &bo, &character("\u{200B}\u{200B}\u{200B}", ClassId::Rogue)).await.status(),
        400
    );
    assert_eq!(me(&server, &bo).await.character, None);
}

#[tokio::test]
async fn requests_from_another_origin_are_refused() {
    let server = common::start(Config::for_tests()).await;
    let cookie = dev_login(&server, "ada").await;
    let put = |origin: &'static str| {
        client()
            .put(format!("{}/api/character", server.http))
            .header("cookie", &cookie)
            .header("origin", origin)
            .json(&character("Ada", ClassId::Mage))
            .send()
    };
    assert_eq!(put("https://evil.example").await.unwrap().status(), 403);
    assert_eq!(me(&server, &cookie).await.character, None);
    assert_eq!(put("http://localhost:8080").await.unwrap().status(), 204);

    let forged_logout = client()
        .post(format!("{}/auth/logout", server.http))
        .header("cookie", &cookie)
        .header("origin", "https://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(forged_logout.status(), 403);
    assert!(me(&server, &cookie).await.character.is_some());
}
