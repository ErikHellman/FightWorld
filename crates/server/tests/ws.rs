use std::time::Duration;

use fightworld_protocol::{ClassId, ClientMsg, EntityState, ServerMsg, decode, encode};
use fightworld_server::{Config, app};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn start_server(dev_login: bool) -> String {
    start_server_with(dev_login, None).await
}

async fn start_server_with(dev_login: bool, world_seed: Option<u64>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let config = Config { static_dir: std::env::temp_dir(), dev_login, world_seed };
    let router = app(&config);
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("ws://{addr}/ws")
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

async fn join(url: &str, name: &str) -> (Ws, u32) {
    let (mut ws, _) = connect_async(url).await.unwrap();
    send(&mut ws, &ClientMsg::Hello { name: name.into(), class: ClassId::Knight }).await;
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
async fn two_clients_see_each_other_move() {
    let url = start_server(true).await;
    let (mut a, a_id) = join(&url, "A").await;
    let (mut b, b_id) = join(&url, "B").await;
    assert_ne!(a_id, b_id);

    let (_, before) = snapshot_where(&mut a, |_, e| e.len() == 2).await;
    let start_x = find(&before, a_id).x;

    for seq in 1..=10 {
        send(&mut a, &ClientMsg::Input { seq, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0 }).await;
    }
    let (_, after) = snapshot_where(&mut a, |seq, _| seq == 10).await;
    let moved = find(&after, a_id).x - start_x;
    assert!((moved - 3.5).abs() < 1e-3, "moved {moved}");

    let (_, seen_by_b) = snapshot_where(&mut b, |_, e| (find(e, a_id).x - start_x - 3.5).abs() < 1e-3).await;
    assert_eq!(seen_by_b.len(), 2);
}

#[tokio::test]
async fn joiner_is_told_about_existing_players_and_leavers() {
    let url = start_server(true).await;
    let (mut a, a_id) = join(&url, "A").await;
    let (mut b, b_id) = join(&url, "B").await;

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
async fn garbage_frame_disconnects_only_that_client() {
    let url = start_server(true).await;
    let (mut good, _) = join(&url, "Good").await;
    let (mut bad, bad_id) = join(&url, "Bad").await;

    bad.send(Message::Binary(vec![0xff, 0x00, 0x13].into())).await.unwrap();
    expect_closed(&mut bad).await;
    loop {
        if let Some(ServerMsg::Despawned { id }) = recv(&mut good).await {
            assert_eq!(id, bad_id);
            break;
        }
    }
    // Server still accepts new players.
    join(&url, "Later").await;
}

#[tokio::test]
async fn oversized_frame_is_refused() {
    let url = start_server(true).await;
    let (mut ws, _) = connect_async(&url).await.unwrap();
    // A valid Hello that only the frame size limit can refuse.
    let _ = ws
        .send(Message::Binary(encode(&ClientMsg::Hello { name: "x".repeat(4000), class: ClassId::Knight }).into()))
        .await;
    let reply = recv(&mut ws).await;
    assert!(!matches!(reply, Some(ServerMsg::Welcome { .. })), "got {reply:?}");
}

#[tokio::test]
async fn hello_is_rejected_without_dev_login() {
    let url = start_server(false).await;
    let (mut ws, _) = connect_async(&url).await.unwrap();
    send(&mut ws, &ClientMsg::Hello { name: "A".into(), class: ClassId::Knight }).await;
    assert_eq!(recv(&mut ws).await, Some(ServerMsg::Rejected { reason: "sign-in required".into() }));
}

#[tokio::test]
async fn first_message_must_be_hello() {
    let url = start_server(true).await;
    let (mut ws, _) = connect_async(&url).await.unwrap();
    send(&mut ws, &ClientMsg::Input { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0 }).await;
    assert_eq!(recv(&mut ws).await, Some(ServerMsg::Rejected { reason: "expected Hello".into() }));
}

#[tokio::test]
async fn world_is_sent_right_after_welcome() {
    let url = start_server_with(true, Some(7)).await;
    let (mut ws, _) = join(&url, "A").await;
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
