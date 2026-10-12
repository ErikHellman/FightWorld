mod common;

use std::time::Duration;

use common::{TestServer, character, dev_login, save_character};
use fightworld_game::combat::defs::{Effect, kit};
use fightworld_game::tavern::TAVERN;
use fightworld_protocol::{
    Action, Body, ClassId, ClientMsg, EntityState, EquipSlot, Event, FLAG_DEAD, InventoryView, ServerMsg, SkillRef,
    WorldInfo, decode, encode,
};
use fightworld_server::config::Config;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn start() -> TestServer {
    common::start(Config::for_tests()).await
}

/// Opens the game socket with a session cookie. Err holds the HTTP status of a refused upgrade.
async fn open(server: &TestServer, cookie: Option<&str>) -> Result<Ws, u16> {
    open_from(server, cookie, None).await
}

/// Like `open`, but as a browser page at `origin` would.
async fn open_from(server: &TestServer, cookie: Option<&str>, origin: Option<&str>) -> Result<Ws, u16> {
    let mut request = server.ws.as_str().into_client_request().unwrap();
    if let Some(origin) = origin {
        request.headers_mut().insert("origin", origin.parse().unwrap());
    }
    if let Some(cookie) = cookie {
        request.headers_mut().insert("cookie", cookie.parse().unwrap());
    }
    match connect_async(request).await {
        Ok((ws, _)) => Ok(ws),
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) => Err(response.status().as_u16()),
        Err(other) => panic!("unexpected connect error: {other}"),
    }
}

async fn send(ws: &mut Ws, msg: &ClientMsg) {
    ws.send(Message::Binary(encode(msg).into())).await.unwrap();
}

/// Next decoded server message, or None if the connection closed.
async fn recv(ws: &mut Ws) -> Option<ServerMsg> {
    loop {
        let frame =
            tokio::time::timeout(Duration::from_secs(3), ws.next()).await.expect("timed out waiting for server");
        match frame {
            Some(Ok(Message::Binary(bytes))) => return Some(decode(&bytes).unwrap()),
            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return None,
            Some(Ok(_)) => continue,
        }
    }
}

/// Fails instead of hanging if the server keeps the connection open.
async fn expect_closed(ws: &mut Ws) {
    tokio::time::timeout(Duration::from_secs(3), async { while recv(ws).await.is_some() {} })
        .await
        .expect("server did not close the connection");
}

/// Signs in, creates a character named after the account, and joins. Returns (socket, entity id, cookie).
async fn join(server: &TestServer, name: &str, class: ClassId) -> (Ws, u32, String) {
    let cookie = dev_login(server, name).await;
    assert_eq!(save_character(server, &cookie, &character(name, class)).await.status(), 204);
    let (ws, id) = connect(server, &cookie).await;
    (ws, id, cookie)
}

async fn connect(server: &TestServer, cookie: &str) -> (Ws, u32) {
    let mut ws = open(server, Some(cookie)).await.expect("upgrade");
    match recv(&mut ws).await {
        Some(ServerMsg::Welcome { your_id, tick_rate, .. }) => {
            assert_eq!(tick_rate, 20);
            (ws, your_id)
        }
        other => panic!("expected Welcome, got {other:?}"),
    }
}

/// Reads until a snapshot satisfies `pred`, returning (last_input_seq, entities).
async fn snapshot_where(ws: &mut Ws, pred: impl Fn(u32, &[EntityState]) -> bool) -> (u32, Vec<EntityState>) {
    loop {
        if let Some(ServerMsg::Snapshot { last_input_seq, entities, .. }) = recv(ws).await
            && pred(last_input_seq, &entities)
        {
            return (last_input_seq, entities);
        }
    }
}

fn find(entities: &[EntityState], id: u32) -> &EntityState {
    entities.iter().find(|e| e.id == id).unwrap()
}

#[tokio::test]
async fn websocket_requires_a_session() {
    let server = start().await;
    assert_eq!(open(&server, None).await.err(), Some(401));
    assert_eq!(open(&server, Some("fw_session=forged")).await.err(), Some(401));
}

#[tokio::test]
async fn websocket_requires_a_character() {
    let server = start().await;
    let cookie = dev_login(&server, "ada").await;
    assert_eq!(open(&server, Some(&cookie)).await.err(), Some(409));
}

#[tokio::test]
async fn players_join_as_their_stored_character() {
    let server = start().await;
    let cookie = dev_login(&server, "ada").await;
    let mut look = character("Ada", ClassId::Mage);
    look.appearance.color_scheme = 2;
    look.appearance.show_headgear = false;
    save_character(&server, &cookie, &look).await;
    let (mut ws, id) = connect(&server, &cookie).await;
    loop {
        if let Some(ServerMsg::Spawned { info }) = recv(&mut ws).await {
            assert_eq!(info.id, id);
            assert_eq!(info.name, "Ada");
            assert_eq!(info.body, Body::Player { appearance: look.appearance });
            break;
        }
    }
}

#[tokio::test]
async fn two_clients_see_each_other_move() {
    let server = start().await;
    let (mut a, a_id, _) = join(&server, "Ada", ClassId::Knight).await;
    let (mut b, b_id, _) = join(&server, "Bob", ClassId::Mage).await;
    assert_ne!(a_id, b_id);

    let (_, before) = snapshot_where(&mut a, |_, e| e.len() == 2).await;
    let start_x = find(&before, a_id).x;

    for seq in 1..=10 {
        send(&mut a, &ClientMsg::Input { seq, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::None })
            .await;
    }
    let (_, after) = snapshot_where(&mut a, |seq, _| seq == 10).await;
    let moved = find(&after, a_id).x - start_x;
    assert!((moved - 3.5).abs() < 1e-3, "moved {moved}");

    let (_, seen_by_b) = snapshot_where(&mut b, |_, e| (find(e, a_id).x - start_x - 3.5).abs() < 1e-3).await;
    assert_eq!(seen_by_b.len(), 2);
}

#[tokio::test]
async fn joiner_is_told_about_existing_players_and_leavers() {
    let server = start().await;
    let (mut a, a_id, _) = join(&server, "Ada", ClassId::Knight).await;
    let (mut b, b_id, _) = join(&server, "Bob", ClassId::Mage).await;

    let mut spawned = vec![];
    while spawned.len() < 2 {
        if let Some(ServerMsg::Spawned { info }) = recv(&mut b).await {
            spawned.push(info.id);
        }
    }
    spawned.sort();
    assert_eq!(spawned, vec![a_id, b_id]);

    drop(b);
    loop {
        if let Some(ServerMsg::Despawned { id }) = recv(&mut a).await {
            assert_eq!(id, b_id);
            break;
        }
    }
    snapshot_where(&mut a, |_, e| e.len() == 1).await;
}

#[tokio::test]
async fn a_second_connection_takes_over_the_same_character() {
    let server = start().await;
    let (mut first, first_id, cookie) = join(&server, "Ada", ClassId::Knight).await;
    let (mut second, second_id) = connect(&server, &cookie).await;
    assert_eq!(first_id, second_id, "the same character, not a new one");

    let mut told = false;
    while let Some(msg) = recv(&mut first).await {
        if let ServerMsg::Rejected { reason } = msg {
            assert_eq!(reason, "You signed in from another window.");
            told = true;
        }
    }
    assert!(told, "the first connection was closed without an explanation");
    // The first connection closing does not start the grace: well after it would have run out,
    // the character is still there and alive.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let (_, entities) = snapshot_where(&mut second, |_, e| e.len() == 1).await;
    assert_eq!(entities[0].id, second_id);
    assert_eq!(entities[0].flags & FLAG_DEAD, 0);
}

/// Reads until the server sends the player's inventory.
async fn inventory(ws: &mut Ws) -> InventoryView {
    loop {
        match recv(ws).await.expect("the connection closed before an inventory arrived") {
            ServerMsg::Inventory { inventory } => return inventory,
            _ => continue,
        }
    }
}

#[tokio::test]
async fn the_catalogue_and_the_starter_kit_arrive_on_joining() {
    let server = start().await;
    let cookie = dev_login(&server, "ada").await;
    save_character(&server, &cookie, &character("Ada", ClassId::Knight)).await;
    let mut ws = open(&server, Some(&cookie)).await.unwrap();
    let Some(ServerMsg::Welcome { items, kit, .. }) = recv(&mut ws).await else { panic!("expected Welcome") };
    assert!(items.len() > 40);
    assert!(items.iter().enumerate().all(|(i, item)| usize::from(item.id) == i));
    assert_eq!(kit.iter().map(|s| s.unlock_level).collect::<Vec<_>>(), [1, 1, 3, 6, 1]);
    let bag = inventory(&mut ws).await;
    assert_eq!(bag.slots.len(), 16);
    let weapon = bag.weapon.expect("a starter weapon");
    assert_eq!(items[usize::from(weapon)].name, "Sword");
}

#[tokio::test]
async fn reconnecting_within_the_grace_resumes_the_same_character() {
    let server = start().await;
    let (ws, id, cookie) = join(&server, "Ada", ClassId::Mage).await;
    drop(ws);
    // Long enough for the server to notice and start the grace, so this is a return, not a takeover.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let (mut again, again_id) = connect(&server, &cookie).await;
    assert_eq!(again_id, id);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let (_, entities) = snapshot_where(&mut again, |_, e| !e.is_empty()).await;
    assert_eq!(find(&entities, id).flags & FLAG_DEAD, 0, "it did not die at the end of the grace");
}

#[tokio::test]
async fn signing_out_in_the_world_costs_the_death_drops() {
    let server = start().await;
    let (mut ws, _, cookie) = join(&server, "Ada", ClassId::Knight).await;
    assert!(inventory(&mut ws).await.offhand.is_some());
    let response =
        common::client().post(format!("{}/auth/logout", server.http)).header("cookie", &cookie).send().await.unwrap();
    assert_eq!(response.status(), 204);
    expect_closed(&mut ws).await;

    // The same dev account signs in again at once, without waiting for the save to land, and still
    // finds its character poorer: the shield was the only worn item it could lose (a starter weapon
    // is never lost).
    let cookie = dev_login(&server, "Ada").await;
    let (mut ws, _) = connect(&server, &cookie).await;
    let bag = inventory(&mut ws).await;
    assert_eq!(bag.offhand, None);
    assert!(bag.weapon.is_some());
}

#[tokio::test]
async fn garbage_frame_disconnects_only_that_client() {
    let server = start().await;
    let (mut good, _, _) = join(&server, "Good", ClassId::Knight).await;
    let (mut bad, bad_id, _) = join(&server, "Bad", ClassId::Knight).await;

    bad.send(Message::Binary(vec![0xff, 0x00, 0x13].into())).await.unwrap();
    expect_closed(&mut bad).await;
    loop {
        if let Some(ServerMsg::Despawned { id }) = recv(&mut good).await {
            assert_eq!(id, bad_id);
            break;
        }
    }
    // Server still accepts new players.
    join(&server, "Later", ClassId::Knight).await;
}

#[tokio::test]
async fn oversized_frame_closes_the_connection() {
    let server = start().await;
    let (mut ws, _, _) = join(&server, "Big", ClassId::Knight).await;
    // Valid MessagePack that only the frame size limit can refuse: a long string.
    let big = encode(&"x".repeat(4000));
    let _ = ws.send(Message::Binary(big.into())).await;
    expect_closed(&mut ws).await;
}

#[tokio::test]
async fn world_is_sent_right_after_welcome() {
    let server = common::start(Config { world_seed: Some(7), ..Config::for_tests() }).await;
    let (mut ws, _, _) = join(&server, "Ada", ClassId::Knight).await;
    match recv(&mut ws).await {
        Some(ServerMsg::World { world }) => {
            assert_eq!(world.radius, 250.0);
            assert_eq!(world.heights.len(), (world.grid_size * world.grid_size * 2) as usize);
            assert!(world.placements.len() > 2000);
            assert!(!world.models.is_empty());
        }
        other => panic!("expected World, got {other:?}"),
    }
}

#[tokio::test]
async fn pages_on_other_origins_cannot_open_the_socket() {
    let server = start().await;
    let (_ws, _, cookie) = join(&server, "Ada", ClassId::Knight).await;
    assert_eq!(open_from(&server, Some(&cookie), Some("https://evil.example")).await.err(), Some(403));
    assert_eq!(open_from(&server, Some(&cookie), Some("http://localhost.evil.example")).await.err(), Some(403));
    assert!(open_from(&server, Some(&cookie), Some("http://localhost:8080")).await.is_ok());

    // Without the dev login, other ports on localhost are other origins too.
    let strict = common::start(Config { dev_login: false, ..Config::for_tests() }).await;
    assert_eq!(open_from(&strict, None, Some("http://localhost:5173")).await.err(), Some(403));
}

/// Reads until the server closes the socket and returns the reason it gave, if any.
async fn closing_reason(ws: &mut Ws) -> Option<String> {
    let mut reason = None;
    tokio::time::timeout(Duration::from_secs(3), async {
        while let Some(msg) = recv(ws).await {
            if let ServerMsg::Rejected { reason: r } = msg {
                reason = Some(r);
            }
        }
    })
    .await
    .expect("server did not close the connection");
    reason
}

#[tokio::test]
async fn signing_out_ends_the_game_connection() {
    let server = start().await;
    let (mut ws, _, cookie) = join(&server, "Ada", ClassId::Knight).await;
    let response =
        common::client().post(format!("{}/auth/logout", server.http)).header("cookie", &cookie).send().await.unwrap();
    assert_eq!(response.status(), 204);
    assert_eq!(closing_reason(&mut ws).await.as_deref(), Some("You signed out."));
}

#[tokio::test]
async fn replacing_the_character_ends_the_game_connection() {
    let server = start().await;
    let (mut ws, _, cookie) = join(&server, "Ada", ClassId::Knight).await;
    assert_eq!(save_character(&server, &cookie, &character("Grog", ClassId::Barbarian)).await.status(), 204);
    assert_eq!(closing_reason(&mut ws).await.as_deref(), Some("Your character changed. Enter the world again."));
    // The next connection plays the new character.
    let (mut again, id) = connect(&server, &cookie).await;
    loop {
        if let Some(ServerMsg::Spawned { info }) = recv(&mut again).await
            && info.id == id
        {
            assert_eq!(info.name, "Grog");
            break;
        }
    }
}

#[tokio::test]
async fn welcome_describes_the_kit() {
    let server = start().await;
    let cookie = dev_login(&server, "ada").await;
    save_character(&server, &cookie, &character("Ada", ClassId::Mage)).await;
    let mut ws = open(&server, Some(&cookie)).await.unwrap();
    match recv(&mut ws).await {
        Some(ServerMsg::Welcome { max_resource, kit, .. }) => {
            assert_eq!(max_resource, 100.0);
            let names: Vec<&str> = kit.iter().map(|s| s.name.as_str()).collect();
            assert_eq!(names, ["Arcane Bolt", "Fireball", "Frost Nova", "Blink", "Dodge"]);
        }
        other => panic!("expected Welcome, got {other:?}"),
    }
}

#[tokio::test]
async fn a_shot_hurts_another_player_and_everyone_hears_about_it() {
    let server = start().await;
    let (mut mage, mage_id, _) = join(&server, "Ada", ClassId::Mage).await;
    let (mut knight, knight_id, _) = join(&server, "Bob", ClassId::Knight).await;

    let (_, entities) = snapshot_where(&mut mage, |_, e| e.len() == 2).await;
    let (me, them) = (find(&entities, mage_id).clone(), find(&entities, knight_id).clone());
    let full = kit(ClassId::Knight).max_hp as u16;
    assert_eq!(them.hp, full);
    let Effect::Shots { shot, .. } = kit(ClassId::Mage).attack.effect else { panic!("the mage's attack is a bolt") };
    let bolt = shot.damage.round() as u16;

    // Keep casting at the knight; the first bolts are absorbed by spawn protection.
    let mut seq = 0;
    let mut heard_damage = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !heard_damage {
        assert!(tokio::time::Instant::now() < deadline, "no damage within 10 seconds");
        seq += 1;
        let aim = ClientMsg::Input {
            seq,
            move_x: 0.0,
            move_z: 0.0,
            aim_x: them.x - me.x,
            aim_z: them.z - me.z,
            action: Action::Attack,
        };
        send(&mut mage, &aim).await;
        match recv(&mut mage).await {
            Some(ServerMsg::Events { events }) => {
                heard_damage = events.iter().any(|e| {
                    matches!(e, Event::Damage { target, attacker, source, amount, .. }
                        if *amount == bolt
                            && *target == knight_id
                            && *attacker == Some(mage_id)
                            && *source == Some(SkillRef::Class { class: ClassId::Mage, slot: 0 }))
                });
            }
            Some(ServerMsg::Snapshot { you, .. }) => assert!(you.resource > 0.0),
            _ => {}
        }
    }
    // The victim sees its own health drop and hears the same event.
    let (_, seen) = snapshot_where(&mut knight, |_, e| find(e, knight_id).hp < full).await;
    assert_eq!(find(&seen, knight_id).hp % bolt, full % bolt);
}

#[tokio::test]
async fn monsters_appear_in_a_generated_world() {
    let server = common::start(Config { world_seed: Some(7), ..Config::for_tests() }).await;
    let (mut ws, _, _) = join(&server, "Ada", ClassId::Knight).await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        assert!(tokio::time::Instant::now() < deadline, "no monster appeared within 5 seconds");
        if let Some(ServerMsg::Spawned { info }) = recv(&mut ws).await
            && let Body::Monster { .. } = info.body
        {
            assert!(info.level >= 1 && info.max_hp > 0 && !info.name.is_empty());
            break;
        }
    }
}

/// Walks `id` toward the tavern's entrance until a snapshot shows it inside.
async fn walk_into_the_tavern(ws: &mut Ws, id: u32) {
    for seq in 1..=400 {
        let (_, entities) = snapshot_where(ws, |_, es| es.iter().any(|e| e.id == id)).await;
        let me = find(&entities, id);
        if me.z > TAVERN.z - TAVERN.half_depth {
            return;
        }
        let (dx, dz) = (TAVERN.entrance.x - me.x, TAVERN.entrance.z - me.z);
        let len = dx.hypot(dz).max(1e-3);
        let (move_x, move_z) = (dx / len, dz / len);
        send(ws, &ClientMsg::Input { seq, move_x, move_z, aim_x: move_x, aim_z: move_z, action: Action::None }).await;
    }
    panic!("never reached the tavern");
}

#[tokio::test]
async fn a_player_who_leaves_from_the_tavern_keeps_everything() {
    let server = start().await;
    let (mut ws, id, cookie) = join(&server, "Ada", ClassId::Knight).await;
    walk_into_the_tavern(&mut ws, id).await;
    send(&mut ws, &ClientMsg::LeaveGame).await;
    loop {
        match recv(&mut ws).await {
            Some(ServerMsg::Rejected { reason }) => {
                assert!(reason.contains("saved"), "{reason}");
                break;
            }
            Some(ServerMsg::Events { events }) => {
                assert!(!events.iter().any(|e| matches!(e, Event::Died { id: dead, .. } if *dead == id)));
            }
            Some(_) => {}
            None => panic!("closed without a reason"),
        }
    }
    expect_closed(&mut ws).await;
    let (mut again, _) = connect(&server, &cookie).await;
    loop {
        if let Some(ServerMsg::Inventory { inventory }) = recv(&mut again).await {
            assert!(inventory.offhand.is_some(), "the shield was not lost");
            break;
        }
    }
}

#[tokio::test]
async fn joiners_learn_the_sky_and_the_standings_and_hear_each_other_chat() {
    let server = start().await;
    let (mut a, _, _) = join(&server, "Ada", ClassId::Knight).await;
    let (mut b, _, _) = join(&server, "Bob", ClassId::Mage).await;

    // Bob's own arrival: the time of day, then a leaderboard with both of them on it, online.
    let (mut sky, mut standings) = (false, false);
    while !(sky && standings) {
        match recv(&mut b).await.expect("the connection stays open") {
            ServerMsg::Sky { seconds, raining } => {
                assert!((0.0..1440.0).contains(&seconds));
                assert!(!raining, "a new world is dry");
                sky = true;
            }
            ServerMsg::Leaderboard { entries } => {
                let mut names: Vec<&str> = entries.iter().filter(|e| e.online).map(|e| e.name.as_str()).collect();
                names.sort();
                standings = names == ["Ada", "Bob"];
            }
            _ => {}
        }
    }

    send(&mut b, &ClientMsg::Chat { text: "  hello\u{200B}   Ada ".into() }).await;
    for ws in [&mut a, &mut b] {
        loop {
            if let Some(ServerMsg::Chat { from, text }) = recv(ws).await {
                assert_eq!((from.as_str(), text.as_str()), ("Bob", "hello Ada"));
                break;
            }
        }
    }
}

/// Reads until a notice arrives, returning its text.
async fn notice(ws: &mut Ws) -> String {
    loop {
        match recv(ws).await {
            Some(ServerMsg::Notice { text }) => return text,
            Some(_) => continue,
            None => panic!("closed while waiting for a notice"),
        }
    }
}

/// Sends a chat command, waiting out the one-a-second limit first.
async fn command(ws: &mut Ws, text: &str) -> String {
    tokio::time::sleep(Duration::from_millis(1100)).await;
    send(ws, &ClientMsg::Chat { text: text.into() }).await;
    notice(ws).await
}

async fn start_with_admin(admin: &str) -> TestServer {
    common::start(Config { admins: vec![format!("dev:{admin}")], ..Config::for_tests() }).await
}

#[tokio::test]
async fn players_can_report_and_only_admins_can_moderate() {
    let server = start_with_admin("mod").await;
    let (mut bo, _, _) = join(&server, "bo", ClassId::Knight).await;
    let (mut admin, _, _) = join(&server, "mod", ClassId::Knight).await;
    assert!(command(&mut bo, "/report nobody hi").await.contains("Nobody here is called"));
    assert!(command(&mut bo, "/report mod spamming the plaza").await.starts_with("Thank you."));
    assert_eq!(command(&mut bo, "/kick mod").await, "Only moderators can use /kick.");
    assert!(command(&mut bo, "/frobnicate").await.contains("/help"));
    assert!(command(&mut admin, "/reports").await.contains("bo about mod: spamming the plaza"));
    assert!(command(&mut admin, "/stats").await.starts_with("Last 24 hours:"));
}

#[tokio::test]
async fn a_muted_player_is_told_and_heard_by_nobody() {
    let server = start_with_admin("mod").await;
    let (mut bo, _, _) = join(&server, "bo", ClassId::Knight).await;
    let (mut admin, _, _) = join(&server, "mod", ClassId::Knight).await;
    assert_eq!(command(&mut admin, "/mute bo 5").await, "bo is muted for 5 minutes.");
    assert_eq!(notice(&mut bo).await, "A moderator muted you.");
    send(&mut bo, &ClientMsg::Chat { text: "hello?".into() }).await;
    assert_eq!(notice(&mut bo).await, "You are muted for 5 more minutes.");
    assert_eq!(command(&mut admin, "/unmute bo").await, "bo may speak again.");
    send(&mut bo, &ClientMsg::Chat { text: "back".into() }).await;
    loop {
        if let Some(ServerMsg::Chat { from, text }) = recv(&mut admin).await {
            assert_eq!((from.as_str(), text.as_str()), ("bo", "back"));
            break;
        }
    }
}

#[tokio::test]
async fn a_banned_player_is_removed_and_kept_out_until_unbanned() {
    let server = start_with_admin("mod").await;
    let (mut bo, _, bo_cookie) = join(&server, "bo", ClassId::Knight).await;
    let (mut admin, _, _) = join(&server, "mod", ClassId::Knight).await;
    assert_eq!(command(&mut admin, "/ban bo 2 griefing").await, "bo is banned for 2 hours.");
    loop {
        match recv(&mut bo).await {
            Some(ServerMsg::Rejected { reason }) => {
                assert_eq!(reason, "A moderator banned you from the game.");
                break;
            }
            Some(_) => continue,
            None => panic!("closed without a reason"),
        }
    }
    let mut again = open(&server, Some(&bo_cookie)).await.expect("upgrade");
    match recv(&mut again).await {
        Some(ServerMsg::Rejected { reason }) => assert_eq!(reason, "You are banned for 2 hours. Reason: griefing"),
        other => panic!("expected the ban, got {other:?}"),
    }
    assert_eq!(command(&mut admin, "/unban bo").await, "bo may play again.");
    let _ = connect(&server, &bo_cookie).await;
}

async fn start_worlds(worlds: usize) -> TestServer {
    common::start(Config { worlds, admins: vec!["dev:mod".into()], ..Config::for_tests() }).await
}

/// Opens the game socket for one world, `?world=<world>`.
async fn open_world(server: &TestServer, cookie: &str, world: &str) -> Ws {
    let mut request = format!("{}?world={world}", server.ws).into_client_request().unwrap();
    request.headers_mut().insert("cookie", cookie.parse().unwrap());
    connect_async(request).await.expect("upgrade").0
}

/// Signs in, creates a character named after the account, and joins that world.
async fn join_world(server: &TestServer, name: &str, world: u32) -> (Ws, u32, String) {
    let cookie = dev_login(server, name).await;
    assert_eq!(save_character(server, &cookie, &character(name, ClassId::Knight)).await.status(), 204);
    let mut ws = open_world(server, &cookie, &world.to_string()).await;
    match recv(&mut ws).await {
        Some(ServerMsg::Welcome { your_id, .. }) => (ws, your_id, cookie),
        other => panic!("expected Welcome, got {other:?}"),
    }
}

async fn world_list(server: &TestServer) -> Vec<WorldInfo> {
    let response = common::client().get(format!("{}/api/worlds", server.http)).send().await.unwrap();
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}

/// The first message, which for a refused connection is the refusal.
async fn refusal(ws: &mut Ws) -> String {
    match recv(ws).await {
        Some(ServerMsg::Rejected { reason }) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Reads until the server closes the socket, returning the close code it gave.
async fn close_code(ws: &mut Ws) -> Option<u16> {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match ws.next().await {
                Some(Ok(Message::Close(frame))) => return frame.map(|f| u16::from(f.code)),
                Some(Ok(_)) => continue,
                Some(Err(_)) | None => return None,
            }
        }
    })
    .await
    .expect("server did not close the connection")
}

#[tokio::test]
async fn worlds_are_listed_with_how_many_are_in_each() {
    let server = start_worlds(2).await;
    let listed = world_list(&server).await;
    let names: Vec<&str> = listed.iter().map(|w| w.name.as_str()).collect();
    assert_eq!(names, ["Ashvale", "Brightmoor"]);
    assert_eq!(listed[1], WorldInfo { id: 1, name: "Brightmoor".into(), online: 0, capacity: 60 });
    let (_ada, _, _) = join_world(&server, "Ada", 1).await;
    let listed = world_list(&server).await;
    assert_eq!((listed[0].online, listed[1].online), (0, 1));
}

#[tokio::test]
async fn one_world_lists_itself_and_needs_no_choice() {
    let server = start().await;
    assert_eq!(world_list(&server).await.len(), 1);
    let (_ada, _, cookie) = join(&server, "Ada", ClassId::Knight).await;
    // Naming the only world is the same as naming none: the same character, taken over.
    let mut again = open_world(&server, &cookie, "0").await;
    assert!(matches!(recv(&mut again).await, Some(ServerMsg::Welcome { .. })));
}

#[tokio::test]
async fn players_in_different_worlds_do_not_meet_but_share_the_leaderboard() {
    let server = start_worlds(2).await;
    let (mut ada, ada_id, _) = join_world(&server, "Ada", 0).await;
    let (_bo, _, _) = join_world(&server, "Bo", 1).await;
    // Bo shows on Ada's leaderboard, online, within a second or so.
    loop {
        if let Some(ServerMsg::Leaderboard { entries }) = recv(&mut ada).await
            && entries.iter().any(|e| e.name == "Bo" && e.online)
        {
            break;
        }
    }
    let (_, entities) = snapshot_where(&mut ada, |_, _| true).await;
    let ids: Vec<u32> = entities.iter().map(|e| e.id).collect();
    assert_eq!(ids, vec![ada_id], "Ada's world holds only Ada");
}

#[tokio::test]
async fn an_unknown_world_is_refused() {
    let server = start_worlds(2).await;
    let cookie = dev_login(&server, "ada").await;
    save_character(&server, &cookie, &character("Ada", ClassId::Knight)).await;
    for world in ["2", "-1", "x"] {
        let mut ws = open_world(&server, &cookie, world).await;
        assert_eq!(refusal(&mut ws).await, "There is no such world. Pick another one.");
    }
}

#[tokio::test]
async fn a_character_in_one_world_cannot_enter_another_until_it_leaves() {
    let server = start_worlds(2).await;
    let (mut ada, _, cookie) = join_world(&server, "Ada", 0).await;
    let mut elsewhere = open_world(&server, &cookie, "1").await;
    assert_eq!(
        refusal(&mut elsewhere).await,
        "Ada is still in Ashvale. Go back there, or leave from its tavern first."
    );
    // The first window plays on, untouched.
    snapshot_where(&mut ada, |_, _| true).await;
    // Once Ada has gone from Ashvale (the tests' grace is a second), Brightmoor takes her in.
    drop(ada);
    tokio::time::sleep(Duration::from_millis(1600)).await;
    let mut moved = open_world(&server, &cookie, "1").await;
    assert!(matches!(recv(&mut moved).await, Some(ServerMsg::Welcome { .. })));
    let listed = world_list(&server).await;
    assert_eq!((listed[0].online, listed[1].online), (0, 1));
}

#[tokio::test]
async fn a_character_carries_what_it_left_with_into_the_next_world() {
    let server = start_worlds(2).await;
    let (mut ada, id, cookie) = join_world(&server, "Ada", 0).await;
    walk_into_the_tavern(&mut ada, id).await;
    // Changed in Ashvale, so the change is in that world's memory until its save is written;
    // the next world must see it all the same.
    send(&mut ada, &ClientMsg::Unequip { slot: EquipSlot::OffHand }).await;
    let changed = loop {
        if let Some(ServerMsg::Inventory { inventory }) = recv(&mut ada).await
            && inventory.offhand.is_none()
        {
            break inventory;
        }
    };
    send(&mut ada, &ClientMsg::LeaveGame).await;
    expect_closed(&mut ada).await;
    let mut moved = open_world(&server, &cookie, "1").await;
    assert!(matches!(recv(&mut moved).await, Some(ServerMsg::Welcome { .. })));
    assert_eq!(inventory(&mut moved).await, changed);
}

#[tokio::test]
async fn a_full_world_refuses_newcomers_but_not_its_own() {
    let server = common::start(Config { worlds: 2, world_capacity: 1, ..Config::for_tests() }).await;
    let (_ada, _, ada_cookie) = join_world(&server, "Ada", 0).await;
    let bo_cookie = dev_login(&server, "bo").await;
    save_character(&server, &bo_cookie, &character("Bo", ClassId::Knight)).await;
    let mut bo = open_world(&server, &bo_cookie, "0").await;
    assert_eq!(refusal(&mut bo).await, "This world is full. Pick another one.");
    let mut again = open_world(&server, &ada_cookie, "0").await;
    assert!(matches!(recv(&mut again).await, Some(ServerMsg::Welcome { .. })), "a second window takes over");
    let mut bo = open_world(&server, &bo_cookie, "1").await;
    assert!(matches!(recv(&mut bo).await, Some(ServerMsg::Welcome { .. })));
}

#[tokio::test]
async fn moderators_reach_players_in_any_world() {
    let server = start_worlds(2).await;
    let (mut admin, _, _) = join_world(&server, "mod", 0).await;
    let (mut bo, _, _) = join_world(&server, "bo", 1).await;
    assert_eq!(command(&mut admin, "/mute bo 5").await, "bo is muted for 5 minutes.");
    assert_eq!(notice(&mut bo).await, "A moderator muted you.");
    assert_eq!(command(&mut admin, "/kick bo").await, "bo was removed from the game.");
    assert_eq!(closing_reason(&mut bo).await.as_deref(), Some("A moderator removed you from the game."));
}

#[tokio::test]
async fn a_restart_tells_everyone_and_asks_them_to_come_back() {
    let server = start_worlds(2).await;
    let (mut ada, _, cookie) = join_world(&server, "Ada", 0).await;
    let (mut bo, _, _) = join_world(&server, "Bo", 1).await;
    let worlds = server.worlds.clone();
    let drained = tokio::spawn(async move { worlds.drain().await });
    for ws in [&mut ada, &mut bo] {
        assert_eq!(notice(ws).await, "The server is restarting. You'll be back in a moment.");
        assert_eq!(close_code(ws).await, Some(1012), "the code that tells the client to come back");
    }
    tokio::time::timeout(Duration::from_secs(5), drained).await.expect("drained").unwrap();
    // Whoever comes too early is sent off the same way, not into a stopped world.
    let mut early = open_world(&server, &cookie, "0").await;
    assert_eq!(close_code(&mut early).await, Some(1012));
}
