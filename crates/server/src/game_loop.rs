use std::collections::HashMap;
use std::time::Duration;

use fightworld_game::combat::defs::MAX_RESOURCE;
use fightworld_game::map::WorldMap;
use fightworld_game::movement::{PLAYER_SPEED, TICK_DT, TICK_RATE};
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{Character, EntityId, ServerMsg, encode};
use tokio::sync::{mpsc, oneshot};
use tokio::time::MissedTickBehavior;

pub enum Command {
    Join {
        account_id: i64,
        character: Character,
        out: mpsc::Sender<Vec<u8>>,
        reply: oneshot::Sender<EntityId>,
    },
    Input {
        id: EntityId,
        input: MoveInput,
    },
    Leave {
        id: EntityId,
    },
    /// Removes the account's character from the world, telling its connection why.
    Kick {
        account_id: i64,
        reason: &'static str,
    },
}

/// Capacity of each client's outgoing queue.
pub const OUT_QUEUE: usize = 512;
/// Slots kept free for messages that must arrive (world, spawns, combat events); snapshots
/// never use them. Sized so a fight's per-tick events fit for the whole starvation grace.
const SNAPSHOT_RESERVE: usize = 448;
/// Ticks a client may go without room for a snapshot before it is dropped (10 seconds).
const MAX_STARVED_TICKS: u32 = 200;

struct Client {
    out: mpsc::Sender<Vec<u8>>,
    account_id: i64,
    /// Consecutive ticks on which there was no room for a snapshot.
    starved_ticks: u32,
}

type Clients = HashMap<EntityId, Client>;

#[derive(Debug, PartialEq)]
enum SnapshotAction {
    Send,
    Skip,
    Drop,
}

/// Snapshots are replaceable, so a client that is still receiving the world or is on a slow
/// link simply misses some; only one that stays behind for a long time is dropped.
fn snapshot_action(free_slots: usize, starved_ticks: u32) -> SnapshotAction {
    if free_slots > SNAPSHOT_RESERVE {
        SnapshotAction::Send
    } else if starved_ticks >= MAX_STARVED_TICKS {
        SnapshotAction::Drop
    } else {
        SnapshotAction::Skip
    }
}

/// Starts the task that owns the world. Dropping every sender stops it. `monsters` lets the world
/// fill itself with monsters.
pub fn spawn_game(map: WorldMap, monsters: bool) -> mpsc::Sender<Command> {
    let (tx, mut rx) = mpsc::channel(1024);
    // The map never changes, so every joiner gets the same bytes.
    let world_msg = encode(&ServerMsg::World { world: map.to_world_data() });
    tokio::spawn(async move {
        let mut world = World::new(map);
        world.set_spawning(monsters);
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
                    let roster = world.drain_roster();
                    for info in roster.spawned {
                        broadcast(&mut world, &mut clients, &ServerMsg::Spawned { info });
                    }
                    let events = world.drain_events();
                    if !events.is_empty() {
                        broadcast(&mut world, &mut clients, &ServerMsg::Events { events });
                    }
                    // After the events, so a monster's death is heard before it goes.
                    for id in roster.despawned {
                        broadcast(&mut world, &mut clients, &ServerMsg::Despawned { id });
                    }
                    send_snapshots(&mut world, &mut clients);
                }
            }
        }
    });
    tx
}

fn handle(world: &mut World, clients: &mut Clients, world_msg: &[u8], cmd: Command) {
    match cmd {
        Command::Join { account_id, character, out, reply } => {
            // One connection per account: a newer one takes over.
            kick(world, clients, account_id, "You signed in from another window.");
            let id = world.add_player(&character.name, character.appearance);
            let welcome = ServerMsg::Welcome {
                your_id: id,
                tick_rate: TICK_RATE,
                player_speed: PLAYER_SPEED,
                max_resource: MAX_RESOURCE,
                kit: World::kit_info(character.appearance.class),
                items: Vec::new(),
            };
            let _ = out.try_send(encode(&welcome));
            let _ = out.try_send(world_msg.to_vec());
            let deployed = world.deployed();
            if !deployed.is_empty() {
                let _ = out.try_send(encode(&ServerMsg::Events { events: deployed }));
            }
            for info in world.infos() {
                if info.id != id {
                    let _ = out.try_send(encode(&ServerMsg::Spawned { info }));
                }
            }
            clients.insert(id, Client { out, account_id, starved_ticks: 0 });
            let info = world.info(id).expect("player was just added");
            broadcast(world, clients, &ServerMsg::Spawned { info });
            let _ = reply.send(id);
        }
        Command::Input { id, input } => world.queue_input(id, input),
        Command::Leave { id } => remove(world, clients, id),
        Command::Kick { account_id, reason } => kick(world, clients, account_id, reason),
    }
}

fn kick(world: &mut World, clients: &mut Clients, account_id: i64, reason: &str) {
    let Some(id) = clients.iter().find(|(_, client)| client.account_id == account_id).map(|(&id, _)| id) else {
        return;
    };
    if let Some(client) = clients.get(&id) {
        let _ = client.out.try_send(encode(&ServerMsg::Rejected { reason: reason.to_string() }));
    }
    remove(world, clients, id);
}

fn send_snapshots(world: &mut World, clients: &mut Clients) {
    let tick = world.tick_count();
    let mut dead = vec![];
    for (&id, client) in clients.iter_mut() {
        match snapshot_action(client.out.capacity(), client.starved_ticks) {
            SnapshotAction::Send => {
                client.starved_ticks = 0;
                let Some(you) = world.self_state(id) else { continue };
                let msg = ServerMsg::Snapshot {
                    tick,
                    last_input_seq: world.last_input_seq(id).unwrap_or(0),
                    you,
                    entities: world.states_for(id),
                };
                if client.out.try_send(encode(&msg)).is_err() {
                    dead.push(id);
                }
            }
            SnapshotAction::Skip => client.starved_ticks += 1,
            SnapshotAction::Drop => dead.push(id),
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
        clients.iter().filter(|(_, client)| client.out.try_send(bytes.clone()).is_err()).map(|(&id, _)| id).collect();
    for id in dead {
        remove(world, clients, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshots_are_sent_while_the_queue_has_room() {
        assert_eq!(snapshot_action(OUT_QUEUE, 0), SnapshotAction::Send);
        assert_eq!(snapshot_action(SNAPSHOT_RESERVE + 1, 150), SnapshotAction::Send);
    }

    #[test]
    fn snapshots_are_skipped_not_fatal_while_a_slow_client_catches_up() {
        // The reserve is kept for messages that must not be lost, such as the world itself.
        assert_eq!(snapshot_action(SNAPSHOT_RESERVE, 0), SnapshotAction::Skip);
        assert_eq!(snapshot_action(0, MAX_STARVED_TICKS - 1), SnapshotAction::Skip);
    }

    #[test]
    fn must_arrive_messages_have_room_for_the_whole_grace_period() {
        // A fight produces an Events message on nearly every tick; a client that stalls must
        // be dropped by the starvation rule, not by running out of room for those.
        const { assert!(SNAPSHOT_RESERVE as u32 >= MAX_STARVED_TICKS + 64) };
        const { assert!(OUT_QUEUE > SNAPSHOT_RESERVE + 32) };
    }

    #[test]
    fn a_client_that_never_catches_up_is_dropped() {
        assert_eq!(snapshot_action(0, MAX_STARVED_TICKS), SnapshotAction::Drop);
    }
}
