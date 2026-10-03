use fightworld_game::world::name_key;
use fightworld_protocol::{Appearance, Character, ClassId, Gender};
use fightworld_server::secrets::random_token;
use fightworld_server::store::{Store, StoreError, StoredItems, StoredProgress};

/// The in-memory store always; PostgreSQL too when TEST_DATABASE_URL is set.
async fn stores() -> Vec<Store> {
    let mut stores = vec![Store::memory()];
    if let Ok(url) = std::env::var("TEST_DATABASE_URL") {
        stores.push(Store::postgres(&url).await.expect("connect to TEST_DATABASE_URL"));
    }
    stores
}

/// Unique per run so the PostgreSQL tests can be repeated against the same database.
fn unique(prefix: &str) -> String {
    format!("{prefix}{}", &random_token()[..8])
}

fn character(name: &str) -> Character {
    Character {
        name: name.to_string(),
        gender: Gender::They,
        appearance: Appearance { class: ClassId::Ranger, color_scheme: 3, show_headgear: false, show_back: true },
    }
}

#[tokio::test]
async fn upsert_returns_the_same_account_and_updates_the_name() {
    for store in stores().await {
        let subject = unique("sub");
        let first = store.upsert_account("google", &subject, "Ada").await.unwrap();
        let again = store.upsert_account("google", &subject, "Ada L").await.unwrap();
        assert_eq!(first.id, again.id);
        assert_eq!(again.display_name, "Ada L");
        assert_eq!(again.provider, "google");
        // The same subject at another provider is a different account.
        let other = store.upsert_account("github", &subject, "Ada").await.unwrap();
        assert_ne!(other.id, first.id);
    }
}

#[tokio::test]
async fn sessions_resolve_to_their_account_until_deleted() {
    for store in stores().await {
        let account = store.upsert_account("dev", &unique("sub"), "Bo").await.unwrap();
        let token = store.create_session(account.id).await.unwrap();
        assert_eq!(store.account_for_session(&token).await.unwrap(), Some(account.clone()));
        assert_eq!(store.account_for_session("not-a-token").await.unwrap(), None);
        store.delete_session(&token).await.unwrap();
        assert_eq!(store.account_for_session(&token).await.unwrap(), None);
        // Deleting again is harmless.
        store.delete_session(&token).await.unwrap();
    }
}

#[tokio::test]
async fn expired_sessions_are_not_found() {
    for store in stores().await {
        let account = store.upsert_account("dev", &unique("sub"), "Cy").await.unwrap();
        let token = store.create_session_for(account.id, -1).await.unwrap();
        assert_eq!(store.account_for_session(&token).await.unwrap(), None);
    }
}

#[tokio::test]
async fn characters_are_saved_loaded_and_replaced() {
    for store in stores().await {
        let account = store.upsert_account("dev", &unique("sub"), "Di").await.unwrap();
        assert_eq!(store.character(account.id).await.unwrap(), None);
        let first = character(&unique("Di"));
        store.save_character(account.id, &first).await.unwrap();
        assert_eq!(store.character(account.id).await.unwrap(), Some(first));
        let mut second = character(&unique("Dee"));
        second.appearance.class = ClassId::Mage;
        second.gender = Gender::She;
        store.save_character(account.id, &second).await.unwrap();
        assert_eq!(store.character(account.id).await.unwrap(), Some(second));
    }
}

#[tokio::test]
async fn character_names_are_unique_ignoring_case() {
    for store in stores().await {
        let a = store.upsert_account("dev", &unique("sub"), "A").await.unwrap();
        let b = store.upsert_account("dev", &unique("sub"), "B").await.unwrap();
        let name = unique("Echo");
        store.save_character(a.id, &character(&name)).await.unwrap();
        assert_eq!(store.save_character(b.id, &character(&name.to_uppercase())).await, Err(StoreError::NameTaken));
        // The owner may save again under the same name.
        store.save_character(a.id, &character(&name)).await.unwrap();
        assert_eq!(store.character(b.id).await.unwrap(), None);
    }
}

#[tokio::test]
async fn name_uniqueness_ignores_case_beyond_ascii() {
    for store in stores().await {
        let a = store.upsert_account("dev", &unique("sub"), "A").await.unwrap();
        let b = store.upsert_account("dev", &unique("sub"), "B").await.unwrap();
        let name = unique("Åsa");
        store.save_character(a.id, &character(&name)).await.unwrap();
        assert_eq!(store.save_character(b.id, &character(&name.to_uppercase())).await, Err(StoreError::NameTaken));
    }
}

#[tokio::test]
async fn progress_is_saved_loaded_and_reset_by_a_new_character() {
    for store in stores().await {
        let account = store.upsert_account("dev", &unique("sub"), "Ada").await.unwrap();
        assert_eq!(store.progress(account.id).await.unwrap(), None, "no character, no progress");
        let name = unique("Hero");
        store.save_character(account.id, &character(&name)).await.unwrap();
        assert_eq!(store.progress(account.id).await.unwrap(), Some(StoredProgress::fresh()));

        let saved = StoredProgress {
            level: 9,
            xp: 77,
            gold: 1234,
            kills: 3,
            items: Some(StoredItems {
                slots: vec![Some(("gem".into(), 2)), None],
                weapon: Some("hunters_bow".into()),
                offhand: None,
                trinket: Some("lucky_coin".into()),
            }),
        };
        store.save_progress(account.id, &name_key(&name), &saved).await.unwrap();
        assert_eq!(store.progress(account.id).await.unwrap(), Some(saved.clone()));

        store.save_character(account.id, &character(&unique("Other"))).await.unwrap();
        assert_eq!(
            store.progress(account.id).await.unwrap(),
            Some(StoredProgress::fresh()),
            "a new character starts afresh"
        );
        // A late save for the replaced character changes nothing.
        store.save_progress(account.id, &name_key(&name), &saved).await.unwrap();
        assert_eq!(store.progress(account.id).await.unwrap(), Some(StoredProgress::fresh()));
    }
}
