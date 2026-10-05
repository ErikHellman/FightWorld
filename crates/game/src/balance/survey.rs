//! Whole sets of fights, the same ones for the report and the balance targets.

use fightworld_protocol::{ClassId, MonsterKind};

use super::fights::{Contender, Fight, Heavy, duel, hunt, raid};
use crate::monsters::defs::monster;

/// Distances every pairing starts from: in melee, mid range, long range.
pub const STARTS: [f32; 3] = [6.0, 14.0, 24.0];
pub const DUEL_LEVELS: [u32; 3] = [6, 15, 25];
pub const HUNT_LEVELS: [u32; 3] = [3, 12, 24];
pub const RAID_LEVELS: [u32; 2] = [12, 24];
pub const PARTY_SIZE: usize = 3;
/// Where a hunted monster starts: inside every monster's aggro range.
pub const HUNT_DISTANCE: f32 = 10.0;
pub const COMMONS: [MonsterKind; 6] = [
    MonsterKind::SkeletonMinion,
    MonsterKind::SkeletonRogue,
    MonsterKind::SkeletonWarrior,
    MonsterKind::SkeletonMage,
    MonsterKind::OrcRaider,
    MonsterKind::PlantWarrior,
];
pub const ELITES: [MonsterKind; 3] = [MonsterKind::Necromancer, MonsterKind::OrcBrute, MonsterKind::Werewolf];
pub const BOSSES: [MonsterKind; 2] = [MonsterKind::SkeletonGolem, MonsterKind::BlackKnight];

/// A tally of fights from one side's point of view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Record {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    /// How long each fight lasted.
    pub seconds: Vec<f32>,
    /// Share of health lost in each fight that was won.
    pub lost_in_wins: Vec<f32>,
}

impl Record {
    pub fn add(&mut self, fight: Fight) {
        match fight.won {
            Some(true) => {
                self.wins += 1;
                self.lost_in_wins.push(1.0 - fight.health_left);
            }
            Some(false) => self.losses += 1,
            None => self.draws += 1,
        }
        self.seconds.push(fight.seconds);
    }

    pub fn merge(&mut self, other: &Record) {
        self.wins += other.wins;
        self.losses += other.losses;
        self.draws += other.draws;
        self.seconds.extend(&other.seconds);
        self.lost_in_wins.extend(&other.lost_in_wins);
    }

    pub fn fights(&self) -> u32 {
        self.wins + self.losses + self.draws
    }

    pub fn win_share(&self) -> f32 {
        self.wins as f32 / self.fights().max(1) as f32
    }

    pub fn draw_share(&self) -> f32 {
        self.draws as f32 / self.fights().max(1) as f32
    }

    pub fn median_seconds(&self) -> f32 {
        median(&self.seconds)
    }

    /// Median share of health lost in the fights it won; 1 if it won none.
    pub fn median_lost(&self) -> f32 {
        if self.lost_in_wins.is_empty() { 1.0 } else { median(&self.lost_in_wins) }
    }
}

/// The middle value (the upper one of an even count); 0 for none.
pub fn median(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted[sorted.len() / 2]
}

/// Every class against every other at one level, from every start, with each on the left once.
pub struct DuelGrid {
    pub level: u32,
    /// `cells[a][b]` is class `a`'s record against class `b`, indexed as in `ClassId::ALL`.
    pub cells: Vec<Vec<Record>>,
}

impl DuelGrid {
    pub fn run(level: u32) -> Self {
        let n = ClassId::ALL.len();
        let mut cells = vec![vec![Record::default(); n]; n];
        for (a, &left) in ClassId::ALL.iter().enumerate() {
            for (b, &right) in ClassId::ALL.iter().enumerate() {
                if a == b {
                    continue;
                }
                for distance in STARTS {
                    let fight = duel(Contender::typical(left, level), Contender::typical(right, level), distance);
                    cells[a][b].add(fight);
                    cells[b][a].add(fight.flipped());
                }
            }
        }
        Self { level, cells }
    }

    /// Class `a`'s record against everyone.
    pub fn overall(&self, a: usize) -> Record {
        let mut all = Record::default();
        for record in &self.cells[a] {
            all.merge(record);
        }
        all
    }
}

/// One class against each of `kinds`, one at a time, at `level` plus each kind's own level bonus
/// (what a player meets hunting where monsters have its level).
pub fn hunts(class: ClassId, kinds: &[MonsterKind], level: u32) -> Record {
    let mut record = Record::default();
    for &kind in kinds {
        let foe_level = level + monster(kind).level_bonus;
        record.add(hunt(Contender::typical(class, level), kind, foe_level, HUNT_DISTANCE));
    }
    record
}

/// `size` players of one class against a monster of `kind`, at `level` plus its level bonus.
pub fn raids(class: ClassId, kind: MonsterKind, level: u32, size: usize) -> Fight {
    raid(&vec![Contender::typical(class, level); size], kind, level + monster(kind).level_bonus)
}

/// Median seconds an equal-level common monster takes to kill, over every class and kind.
pub fn common_kill_seconds(level: u32) -> f32 {
    let mut all = Record::default();
    for class in ClassId::ALL {
        all.merge(&hunts(class, &COMMONS, level));
    }
    all.median_seconds()
}

/// The monsters whose heavy moves the "telegraphs work" target measures, with the levels each is
/// met at: the elites where they are hunted, the bosses where they are raided.
pub fn telegraph_trials() -> Vec<(MonsterKind, &'static [u32])> {
    let elites = ELITES.into_iter().map(|kind| (kind, &HUNT_LEVELS as &'static [u32]));
    let bosses = BOSSES.into_iter().map(|kind| (kind, &RAID_LEVELS as &'static [u32]));
    elites.chain(bosses).collect()
}

/// Every class hunting `kind` alone at each of `levels` (plus its level bonus), rolling or steady:
/// the heavy moves it faced and the damage they did, summed.
pub fn heavy_pressure(kind: MonsterKind, levels: &[u32], dodging: bool) -> Heavy {
    let mut total = Heavy::default();
    for class in ClassId::ALL {
        for &level in levels {
            let typical = Contender::typical(class, level);
            let hunter = if dodging { typical } else { typical.steady() };
            total.merge(hunt(hunter, kind, level + monster(kind).level_bonus, HUNT_DISTANCE).heavy);
        }
    }
    total
}
