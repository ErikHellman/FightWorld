use std::collections::HashMap;
use std::time::Duration;

use fightworld_game::map::WorldMap;
use fightworld_game::movement::{PLAYER_SPEED, TICK_DT, TICK_RATE};
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{ClassId, EntityId, ServerMsg, encode};
use tokio::sync::{mpsc, oneshot};
use tokio::time::MissedTickBehavior;

pub enum Command {
    Join { name: String, class: ClassId, out: mpsc::Sender<Vec<u8>>, reply: oneshot::Sender<EntityId> },
    Input { id: EntityId, input: MoveInput },
    Leave { id: EntityId },
}

type Clients = HashMap<EntityId, mpsc::Sender<Vec<u8>>>;

/// Starts the task that owns the world. Dropping every sender stops it.
pub fn spawn_game(map: WorldMap) -> mpsc::Sender<Command> {
    let (tx, mut rx) = mpsc::channel(1024);
    // The map never changes, so every joiner gets the same bytes.
    let world_msg = encode(&ServerMsg::World { world: map.to_world_data() });
    tokio::spawn(async move {
        let mut world = World::new(map);
        let mut clients = Clients::new();
        let mut interval = tokio::time::interval(Duration::from_secs_f32(TICK_DT));
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                cmd = rx.recv() => match cmd {
                    Some(cmd) => handle(&mut world, &mut clients, &world_msg, cmd),
                    None => break,
                },
                _ = interval.tick() => {
                    world.tick();
                    send_snapshots(&mut world, &mut clients);
                }
            }
        }
    });
    tx
}

fn handle(world: &mut World, clients: &mut Clients, world_msg: &[u8], cmd: Command) {
    match cmd {
        Command::Join { name, class, out, reply } => {
            let id = world.add_player(&name, class);
            let welcome = ServerMsg::Welcome { your_id: id, tick_rate: TICK_RATE, player_speed: PLAYER_SPEED };
            let _ = out.try_send(encode(&welcome));
            let _ = out.try_send(world_msg.to_vec());
            for info in world.infos() {
                if info.id != id {
                    let _ = out.try_send(encode(&ServerMsg::Spawned { info }));
                }
            }
            clients.insert(id, out);
            let info = world.info(id).expect("player was just added");
            broadcast(world, clients, &ServerMsg::Spawned { info });
            let _ = reply.send(id);
        }
        Command::Input { id, input } => world.queue_input(id, input),
        Command::Leave { id } => remove(world, clients, id),
    }
}

fn send_snapshots(world: &mut World, clients: &mut Clients) {
    let entities = world.states();
    let tick = world.tick_count();
    let mut dead = vec![];
    for (&id, out) in clients.iter() {
        let msg = ServerMsg::Snapshot {
            tick,
            last_input_seq: world.last_input_seq(id).unwrap_or(0),
            entities: entities.clone(),
        };
        if out.try_send(encode(&msg)).is_err() {
            dead.push(id);
        }
    }
    for id in dead {
        remove(world, clients, id);
    }
}

fn remove(world: &mut World, clients: &mut Clients, id: EntityId) {
    clients.remove(&id);
    if world.remove_player(id) {
        broadcast(world, clients, &ServerMsg::Despawned { id });
    }
}

/// Sends to everyone; clients whose queue is full or closed are removed.
fn broadcast(world: &mut World, clients: &mut Clients, msg: &ServerMsg) {
    let bytes = encode(msg);
    let dead: Vec<EntityId> =
        clients.iter().filter(|(_, out)| out.try_send(bytes.clone()).is_err()).map(|(&id, _)| id).collect();
    for id in dead {
        remove(world, clients, id);
    }
}
