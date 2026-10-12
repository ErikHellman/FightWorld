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
                talents: vec![None, Some("vigor".into())],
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

#[tokio::test]
async fn the_highest_characters_are_listed_best_first() {
    for store in stores().await {
        let tag = unique("T");
        let mut accounts = Vec::new();
        // Levels far above anything else in a shared database, so these lead whatever is there.
        for (i, (level, xp)) in [(1_000_003, 5), (1_000_009, 0), (1_000_003, 70)].into_iter().enumerate() {
            let account = store.upsert_account("dev", &unique("sub"), "x").await.unwrap();
            let name = format!("{tag}{i}");
            store.save_character(account.id, &character(&name)).await.unwrap();
            let progress = StoredProgress { level, xp, kills: i as u32, ..StoredProgress::fresh() };
            store.save_progress(account.id, &name_key(&name), &progress).await.unwrap();
            accounts.push((account.id, name));
        }
        // A character never saved stands at level 1.
        let newcomer = store.upsert_account("dev", &unique("sub"), "x").await.unwrap();
        store.save_character(newcomer.id, &character(&format!("{tag}new"))).await.unwrap();

        let top = store.top_characters(3).await.unwrap();
        let listed: Vec<(i64, &str, u32, u32, u32)> =
            top.iter().map(|r| (r.account_id, r.name.as_str(), r.level, r.xp, r.kills)).collect();
        assert_eq!(
            listed,
            vec![
                (accounts[1].0, accounts[1].1.as_str(), 1_000_009, 0, 1),
                (accounts[2].0, accounts[2].1.as_str(), 1_000_003, 70, 2),
                (accounts[0].0, accounts[0].1.as_str(), 1_000_003, 5, 0),
            ]
        );
        assert_eq!(top[0].class, ClassId::Ranger);
        let everyone = store.top_characters(1_000_000).await.unwrap();
        assert!(everyone.iter().any(|r| r.account_id == newcomer.id && r.level == 1 && r.xp == 0));
        assert!(store.top_characters(0).await.unwrap().is_empty());
    }
}

#[tokio::test]
async fn bans_keep_an_account_out_until_lifted_or_over() {
    for store in stores().await {
        let account = store.upsert_account("dev", &unique("sub"), "Dee").await.unwrap();
        assert_eq!(store.ban_of(account.id).await.unwrap(), None);
        store.ban(account.id, None, "cheating").await.unwrap();
        let ban = store.ban_of(account.id).await.unwrap().expect("banned");
        assert_eq!((ban.seconds_left, ban.reason.as_str()), (None, "cheating"));
        store.ban(account.id, Some(3600), "").await.unwrap();
        let left = store.ban_of(account.id).await.unwrap().expect("banned").seconds_left.expect("for a while");
        assert!((3590..=3600).contains(&left), "{left}");
        store.unban(account.id).await.unwrap();
        assert_eq!(store.ban_of(account.id).await.unwrap(), None);
    }
}

#[tokio::test]
async fn reports_name_both_sides_newest_first() {
    for store in stores().await {
        let reporter = store.upsert_account("dev", &unique("sub"), "Eve").await.unwrap();
        let target = store.upsert_account("dev", &unique("sub"), "Fin").await.unwrap();
        let (eve, fin) = (unique("Eve"), unique("Fin"));
        store.save_character(reporter.id, &character(&eve)).await.unwrap();
        store.save_character(target.id, &character(&fin)).await.unwrap();
        assert_eq!(store.account_by_name(&fin.to_uppercase()).await.unwrap(), Some((target.id, fin.clone())));
        store.add_report(reporter.id, Some(target.id), &fin, "first").await.unwrap();
        store.add_report(reporter.id, Some(target.id), &fin, "second").await.unwrap();
        let reports = store.recent_reports(2).await.unwrap();
        assert_eq!(reports.iter().map(|r| r.reason.as_str()).collect::<Vec<_>>(), vec!["second", "first"]);
        assert_eq!((reports[0].reporter.as_str(), reports[0].target.as_str()), (eve.as_str(), fin.as_str()));
    }
}

#[tokio::test]
async fn play_is_counted_for_the_stats() {
    for store in stores().await {
        let before = store.play_stats().await.unwrap();
        let account = store.upsert_account("dev", &unique("sub"), "Gus").await.unwrap();
        store.record_play(account.id, 600, 1).await.unwrap();
        store.record_play(account.id, 1200, 2).await.unwrap();
        let after = store.play_stats().await.unwrap();
        assert_eq!(after.sessions_day, before.sessions_day + 2);
        assert_eq!(after.players_day, before.players_day + 1);
        assert!(after.median_minutes_week > 0.0);
        assert_eq!(store.identity(account.id).await.unwrap().map(|(p, _)| p), Some("dev".to_string()));
    }
}

/// In one test, because pruning with no idle time takes every low-level guest in the database.
#[tokio::test]
async fn guests_can_be_claimed_by_a_new_identity_and_idle_ones_pruned() {
    use fightworld_server::store::GUEST_PROVIDER;
    use std::time::Duration;

    for store in stores().await {
        // A new identity takes the guest account over, character and all.
        let guest = store.upsert_account(GUEST_PROVIDER, &random_token(), "Guest").await.unwrap();
        let name = unique("Gu");
        store.save_character(guest.id, &character(&name)).await.unwrap();
        let subject = unique("sub");
        let claimed = store.claim_guest(guest.id, "github", &subject, "Gwen").await.unwrap().unwrap();
        assert_eq!(
            (claimed.id, claimed.provider.as_str(), claimed.display_name.as_str()),
            (guest.id, "github", "Gwen")
        );
        assert_eq!(store.identity(guest.id).await.unwrap(), Some(("github".into(), subject.clone())));
        assert_eq!(store.upsert_account("github", &subject, "Gwen").await.unwrap().id, guest.id);
        assert_eq!(store.character(guest.id).await.unwrap().unwrap().name, name);
        // It is no longer a guest, so it cannot be claimed again.
        assert_eq!(store.claim_guest(guest.id, "google", &unique("sub"), "G").await.unwrap(), None);

        // An identity that already has an account does not take a guest over.
        let other = store.upsert_account(GUEST_PROVIDER, &random_token(), "Guest").await.unwrap();
        assert_eq!(store.claim_guest(other.id, "github", &subject, "Gwen").await.unwrap(), None);
        assert_eq!(store.identity(other.id).await.unwrap().unwrap().0, GUEST_PROVIDER);

        // Pruning: recent guests stay; with no idle time, low-level guests go and everything else stays.
        let idle = store.upsert_account(GUEST_PROVIDER, &random_token(), "Guest").await.unwrap();
        let idle_name = unique("Id");
        store.save_character(idle.id, &character(&idle_name)).await.unwrap();
        let token = store.create_session(idle.id).await.unwrap();
        let strong = store.upsert_account(GUEST_PROVIDER, &random_token(), "Guest").await.unwrap();
        let strong_name = unique("St");
        store.save_character(strong.id, &character(&strong_name)).await.unwrap();
        let progress = StoredProgress { level: 7, ..StoredProgress::fresh() };
        store.save_progress(strong.id, &name_key(&strong_name), &progress).await.unwrap();
        let regular = store.upsert_account("dev", &unique("sub"), "Reg").await.unwrap();

        store.prune_guests(Duration::from_secs(3600), 5).await.unwrap();
        assert!(store.identity(idle.id).await.unwrap().is_some());

        assert!(store.prune_guests(Duration::ZERO, 5).await.unwrap() >= 2);
        assert_eq!(store.identity(idle.id).await.unwrap(), None);
        assert_eq!(store.identity(other.id).await.unwrap(), None);
        assert_eq!(store.account_for_session(&token).await.unwrap(), None);
        assert_eq!(store.account_by_name(&idle_name).await.unwrap(), None);
        assert!(store.identity(strong.id).await.unwrap().is_some());
        assert!(store.identity(guest.id).await.unwrap().is_some());
        assert!(store.identity(regular.id).await.unwrap().is_some());
        // A freed name can be taken again.
        let next = store.upsert_account("dev", &unique("sub"), "Next").await.unwrap();
        store.save_character(next.id, &character(&idle_name)).await.unwrap();
    }
}
