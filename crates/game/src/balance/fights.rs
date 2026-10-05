use fightworld_protocol::{
    Appearance, ClassId, EntityId, EntityState, EquipSlot, Event, HIT_HEAVY, MonsterKind, Rarity,
};

use super::bot::{View, decide};
use super::threats::{Windup, Windups, move_def};
use crate::items::defs::gear;
use crate::map::WorldMap;
use crate::movement::TICK_DT;
use crate::world::{MoveInput, Progress, World};

/// Fights still going after this many seconds end in a draw.
pub const FIGHT_LIMIT: f32 = 90.0;
/// The size of the real world, so a fighter backing away meets its edge as it would there.
const ARENA_RADIUS: f32 = 250.0;
/// Where a raided monster starts, from the party.
const RAID_DISTANCE: f32 = 10.0;

/// A scripted player: class, level, the rarity of the class gear it wears, and whether it rolls
/// out of telegraphed heavy moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contender {
    pub class: ClassId,
    pub level: u32,
    pub gear: Rarity,
    pub dodges: bool,
}

impl Contender {
    /// Wearing what a player of `level` usually has: starter gear, rare from level 10, epic from 20;
    /// and rolling out of what it sees coming.
    pub fn typical(class: ClassId, level: u32) -> Self {
        let gear = match level {
            0..=9 => Rarity::Common,
            10..=19 => Rarity::Rare,
            _ => Rarity::Epic,
        };
        Self { class, level, gear, dodges: true }
    }

    /// The same fighter, never rolling.
    pub fn steady(self) -> Self {
        Self { dodges: false, ..self }
    }
}

/// The heavy moves one side's foes began, and the damage those moves did to it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Heavy {
    pub faced: u32,
    pub taken: f32,
}

impl Heavy {
    pub fn merge(&mut self, other: Heavy) {
        self.faced += other.faced;
        self.taken += other.taken;
    }

    /// Damage per heavy move faced; 0 when none was.
    pub fn per_move(&self) -> f32 {
        if self.faced == 0 { 0.0 } else { self.taken / self.faced as f32 }
    }
}

/// How a fight went, seen from the first side.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fight {
    /// `Some(true)` if the first side won, `Some(false)` if it lost, `None` for a draw: time ran
    /// out, or both sides fell on the same tick.
    pub won: Option<bool>,
    pub seconds: f32,
    /// Share of the first side's total health left at the end.
    pub health_left: f32,
    /// Share of the second side's total health left at the end.
    pub foe_health_left: f32,
    /// The heavy moves the second side began and what they did to the first.
    pub heavy: Heavy,
    /// The heavy moves the first side began and what they did to the second.
    pub foe_heavy: Heavy,
}

impl Fight {
    /// The same fight, seen from the second side.
    pub fn flipped(self) -> Fight {
        Fight {
            won: self.won.map(|won| !won),
            seconds: self.seconds,
            health_left: self.foe_health_left,
            foe_health_left: self.health_left,
            heavy: self.foe_heavy,
            foe_heavy: self.heavy,
        }
    }
}

/// Two players fight, starting `distance` apart.
pub fn duel(a: Contender, b: Contender, distance: f32) -> Fight {
    let mut w = arena();
    let first = enter(&mut w, a, -distance / 2.0, 0.0);
    let second = enter(&mut w, b, distance / 2.0, 0.0);
    play(&mut w, vec![(first, Some(a))], vec![(second, Some(b))])
}

/// A player against a monster of `kind` and `level`, starting `distance` apart.
pub fn hunt(hunter: Contender, kind: MonsterKind, level: u32, distance: f32) -> Fight {
    let mut w = arena();
    let player = enter(&mut w, hunter, 0.0, 0.0);
    let monster = w.add_monster(kind, distance, 0.0, level);
    play(&mut w, vec![(player, Some(hunter))], vec![(monster, None)])
}

/// A party against one monster. Party members can hurt each other, as in the game.
pub fn raid(party: &[Contender], kind: MonsterKind, level: u32) -> Fight {
    let mut w = arena();
    let spread = party.len() as f32 - 1.0;
    let players =
        party.iter().enumerate().map(|(i, c)| (enter(&mut w, *c, 0.0, i as f32 * 2.0 - spread), Some(*c))).collect();
    let monster = w.add_monster(kind, RAID_DISTANCE, 0.0, level);
    play(&mut w, players, vec![(monster, None)])
}

fn arena() -> World {
    let mut w = World::new(WorldMap::empty(ARENA_RADIUS));
    w.set_spawning(false);
    w
}

fn enter(w: &mut World, c: Contender, x: f32, z: f32) -> EntityId {
    let mut progress = Progress::new(c.class);
    progress.level = c.level;
    progress.inventory.weapon = gear(c.class, EquipSlot::Weapon, c.gear);
    progress.inventory.offhand = gear(c.class, EquipSlot::OffHand, c.gear);
    let appearance = Appearance { class: c.class, color_scheme: 0, show_headgear: true, show_back: true };
    let id = w.join(c.class.name(), appearance, progress);
    w.place(id, x, z, 0.0);
    w.end_protection(id);
    id
}

/// A side of a fight: each member, and who it is if a scripted player drives it (a monster's own AI
/// drives it otherwise).
type Side = Vec<(EntityId, Option<Contender>)>;

/// Runs the fight to its end. Fallen players are taken out of the world so they do not respawn.
fn play(w: &mut World, first: Side, second: Side) -> Fight {
    let max = [total_max(w, &first), total_max(w, &second)];
    let mut alive = [first, second];
    // Everyone who started on each side, so blows still count after their maker falls.
    let members: [Vec<EntityId>; 2] = [alive[0].iter().map(|m| m.0).collect(), alive[1].iter().map(|m| m.0).collect()];
    let mut heavy = [Heavy::default(); 2];
    let mut windups = Windups::default();
    let ticks = (FIGHT_LIMIT / TICK_DT).round() as u32;
    for tick in 1..=ticks {
        for side in 0..2 {
            for &(id, who) in &alive[side] {
                if let Some(who) = who {
                    let input = steer(w, id, who, &alive[side], &alive[1 - side], windups.all());
                    w.queue_input(id, input);
                }
            }
        }
        w.tick();
        let events = w.drain_events();
        windups.hear(&events, &w.states());
        for event in &events {
            match *event {
                Event::Action { id, skill, .. } if move_def(skill).is_some_and(|d| d.heavy) => {
                    for side in 0..2 {
                        if members[1 - side].contains(&id) {
                            heavy[side].faced += 1;
                        }
                    }
                }
                Event::Damage { target, attacker: Some(by), flags, amount, .. } if flags & HIT_HEAVY != 0 => {
                    for side in 0..2 {
                        if members[side].contains(&target) && members[1 - side].contains(&by) {
                            heavy[side].taken += amount as f32;
                        }
                    }
                }
                _ => {}
            }
        }
        let fallen: Vec<EntityId> = events
            .iter()
            .filter_map(|e| match e {
                Event::Died { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        for side in &mut alive {
            side.retain(|(id, _)| !fallen.contains(id));
        }
        for id in fallen {
            w.remove_player(id);
        }
        let seconds = tick as f32 * TICK_DT;
        let left = |side: usize| total_hp(w, &alive[side]) / max[side];
        match (alive[0].is_empty(), alive[1].is_empty()) {
            (true, true) => {
                return Fight {
                    won: None,
                    seconds,
                    health_left: 0.0,
                    foe_health_left: 0.0,
                    heavy: heavy[0],
                    foe_heavy: heavy[1],
                };
            }
            (true, false) => {
                return Fight {
                    won: Some(false),
                    seconds,
                    health_left: 0.0,
                    foe_health_left: left(1),
                    heavy: heavy[0],
                    foe_heavy: heavy[1],
                };
            }
            (false, true) => {
                return Fight {
                    won: Some(true),
                    seconds,
                    health_left: left(0),
                    foe_health_left: 0.0,
                    heavy: heavy[0],
                    foe_heavy: heavy[1],
                };
            }
            (false, false) => {}
        }
    }
    let left = |side: usize| total_hp(w, &alive[side]) / max[side];
    Fight {
        won: None,
        seconds: FIGHT_LIMIT,
        health_left: left(0),
        foe_health_left: left(1),
        heavy: heavy[0],
        foe_heavy: heavy[1],
    }
}

/// A scripted player's input this tick: it fights the nearest foe it can see, keeping clear of the
/// `own` side's other members and watching the `foes`' moves under way among `windups`.
fn steer(w: &World, id: EntityId, who: Contender, own: &Side, foes: &Side, windups: &[Windup]) -> MoveInput {
    let visible = w.states_for(id);
    let (Some(me), Some(you)) = (visible.iter().find(|s| s.id == id), w.self_state(id)) else {
        return MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Default::default() };
    };
    let health = me.hp as f32 / w.info(id).map_or(1.0, |i| i.max_hp.max(1) as f32);
    let distance = |s: &&EntityState| (s.x - me.x).hypot(s.z - me.z);
    let foe = visible
        .iter()
        .filter(|s| foes.iter().any(|(f, _)| *f == s.id))
        .min_by(|a, b| distance(a).total_cmp(&distance(b)));
    let allies: Vec<EntityState> =
        visible.iter().filter(|s| s.id != id && own.iter().any(|(a, _)| *a == s.id)).cloned().collect();
    let threats: Vec<Windup> = windups.iter().filter(|t| foes.iter().any(|(f, _)| *f == t.by)).copied().collect();
    decide(&View {
        class: who.class,
        me,
        you: &you,
        health,
        foe,
        allies: &allies,
        threats: &threats,
        dodges: who.dodges,
    })
}

fn total_max(w: &World, side: &Side) -> f32 {
    side.iter().filter_map(|(id, _)| w.info(*id)).map(|i| i.max_hp as f32).sum::<f32>().max(1.0)
}

fn total_hp(w: &World, side: &Side) -> f32 {
    side.iter().filter_map(|(id, _)| w.states_for(*id).into_iter().find(|s| s.id == *id)).map(|s| s.hp as f32).sum()
}
