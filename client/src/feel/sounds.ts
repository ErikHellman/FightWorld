import type { SoundId } from "../audio/ids";
import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { ProjectileKind } from "../protocol/ProjectileKind";
import type { SkillRef } from "../protocol/SkillRef";
import type { StatusName } from "./statuses";

/** What a move sounds like. Sounds only: the server decides what a move does. */
export interface MoveSound {
  /** At the maker as the move starts: a bow drawn, magic gathering. */
  windup: SoundId | null;
  /** At the maker when the wind-up ends: the swing, the shot, the cast. */
  release: SoundId | null;
  /** On each fighter a hit of the move strikes; a blocked hit sounds "hit.blocked" instead. */
  impact: SoundId | null;
  /** Where an area burst of the move goes off. */
  burst: SoundId | null;
}

function move(release: SoundId | null, impact: SoundId | null = null, more: Partial<MoveSound> = {}): MoveSound {
  return { windup: null, release, impact, burst: null, ...more };
}

/** The sound of a hit by a move with no impact of its own, or by one nobody knows. */
export const GENERIC_IMPACT: SoundId = "hit.blunt";
/** For a move nobody knows: silent but for the generic thud of its hits. */
export const DEFAULT_SOUND = move(null, GENERIC_IMPACT);
const DODGE = move("dodge");
const CHARGE: SoundId = "cast.charge";

type Kit = readonly [MoveSound, MoveSound, MoveSound, MoveSound, MoveSound];

/** Attack, skills 1-3 and dodge for each class, in the kit's order (crates/game/src/combat/defs.rs). */
export const CLASS_SOUNDS: Record<ClassId, Kit> = {
  // Slash, Shield Bash, Whirlwind, Block
  Knight: [move("swing.blade", "hit.blade"), move("dash", "hit.blunt"), move("swing.whirl", "hit.blade"), move("block.raise"), DODGE],
  // Chop, Leap Chop (it lands as a burst), Spin, War Cry
  Barbarian: [
    move("swing.heavy", "hit.blade"),
    move("dash", "hit.blade", { burst: "slam" }),
    move("swing.whirl", "hit.blade"),
    move("warcry"),
    DODGE,
  ],
  // Stab, Dash Stab, Smoke Bomb, Knife Fan
  Rogue: [move("swing.light", "hit.blade"), move("dash", "hit.blade"), move("puff"), move("throw", "hit.blade"), DODGE],
  // Shoot, Power Shot, Multi-shot, Snare Trap (it springs as a burst)
  Ranger: [
    move("bow.shoot", "hit.arrow"),
    move("bow.shoot", "hit.arrow", { windup: "bow.draw" }),
    move("bow.shoot", "hit.arrow"),
    move("throw", "hit.blunt", { burst: "trap.snap" }),
    DODGE,
  ],
  // Blast, Deploy Turret (its shots hit as this move), Bomb, Field Repair
  Engineer: [move("gun.shoot", "hit.blunt"), move("throw", "hit.blunt"), move("throw", "hit.blunt"), move("repair"), DODGE],
  // Arcane Bolt, Fireball, Frost Nova (it sounds as its burst), Blink
  Mage: [
    move("cast.arcane", "hit.magic"),
    move("cast.fire", "hit.fire", { windup: CHARGE }),
    move(null, "hit.frost", { windup: CHARGE, burst: "frost.burst" }),
    move("blink"),
    DODGE,
  ],
  // Thorn, Thorn Volley, Entangling Roots, Healing Bloom
  Druid: [move("cast.thorn", "hit.arrow"), move("cast.thorn", "hit.arrow"), move("throw", "hit.blunt"), move("heal"), DODGE],
};

/** Whose voice a monster barks in. */
export type MonsterVoice = "skeleton" | "necro" | "golem" | "orc" | "plant" | "wolf" | "dark";
export type VoiceLine = "aggro" | "attack" | "death";

export interface MonsterSound {
  attack: MoveSound;
  /** DEFAULT_SOUND for a monster without one. */
  special: MoveSound;
  voice: MonsterVoice;
  /** On the large rig: slower, deeper steps. */
  big: boolean;
}

/** Attack and special for each monster (crates/game/src/monsters/defs.rs), its voice, and how big it treads. */
export const MONSTER_SOUNDS: Record<MonsterKind, MonsterSound> = {
  SkeletonMinion: { attack: move("swing.blade", "hit.blade"), special: DEFAULT_SOUND, voice: "skeleton", big: false },
  SkeletonRogue: { attack: move("swing.light", "hit.blade"), special: DEFAULT_SOUND, voice: "skeleton", big: false },
  // Its special is a shield bash.
  SkeletonWarrior: { attack: move("swing.heavy", "hit.blade"), special: move("swing.light", "hit.blunt"), voice: "skeleton", big: false },
  SkeletonMage: { attack: move("cast.arcane", "hit.magic"), special: DEFAULT_SOUND, voice: "skeleton", big: false },
  // Its special is a chilling nova.
  Necromancer: {
    attack: move("cast.arcane", "hit.magic"),
    special: move(null, "hit.frost", { windup: CHARGE, burst: "frost.burst" }),
    voice: "necro",
    big: false,
  },
  SkeletonGolem: {
    attack: move("swing.heavy", "hit.blunt"),
    special: move("swing.whirl", "hit.blunt", { burst: "slam" }),
    voice: "golem",
    big: true,
  },
  OrcRaider: { attack: move("swing.heavy", "hit.blade"), special: DEFAULT_SOUND, voice: "orc", big: false },
  // Its special is a stomp.
  OrcBrute: { attack: move("swing.heavy", "hit.blade"), special: move("slam", "hit.blunt"), voice: "orc", big: true },
  PlantWarrior: { attack: move("swing.light", "hit.arrow"), special: move("cast.thorn", "hit.arrow"), voice: "plant", big: false },
  // Its special is a pounce.
  Werewolf: { attack: move("swing.light", "hit.blade"), special: move("dash", "hit.blade"), voice: "wolf", big: false },
  BlackKnight: {
    attack: move("swing.heavy", "hit.blade"),
    special: move("swing.whirl", "hit.blade", { burst: "slam" }),
    voice: "dark",
    big: true,
  },
};

/** The sound of a move; the default when the move is unknown. */
export function moveSound(ref: SkillRef | null): MoveSound {
  if (!ref) return DEFAULT_SOUND;
  if (ref.type === "Class") return CLASS_SOUNDS[ref.class]?.[ref.slot] ?? DEFAULT_SOUND;
  const sounds = MONSTER_SOUNDS[ref.kind];
  if (!sounds) return DEFAULT_SOUND;
  return ref.special ? sounds.special : sounds.attack;
}

/** A monster's bark for `line`. */
export function voiceSound(kind: MonsterKind, line: VoiceLine): SoundId {
  return `voice.${MONSTER_SOUNDS[kind].voice}.${line}` as SoundId;
}

/** How a kind of projectile sounds leaving (only what no move releases) and ending. */
export interface ProjectileSound {
  launch: SoundId | null;
  /** Where it stops without bursting. */
  land: SoundId | null;
  /** Where it bursts. */
  burst: SoundId | null;
}

export const PROJECTILE_SOUNDS: Record<ProjectileKind, ProjectileSound> = {
  Arrow: { launch: null, land: "land.thunk", burst: null },
  Pellet: { launch: null, land: "land.pellet", burst: null },
  Bolt: { launch: null, land: null, burst: null },
  Fireball: { launch: null, land: null, burst: "explode" },
  Thorn: { launch: null, land: "land.thunk", burst: null },
  Knife: { launch: null, land: "land.thunk", burst: null },
  Bomb: { launch: null, land: "land.pellet", burst: "explode" },
  Roots: { launch: null, land: "roots", burst: "roots" },
  // A turret fires on its own: no move releases its shots.
  TurretShot: { launch: "turret.shoot", land: "land.pellet", burst: null },
};

/** What a fighter coming under a status sounds like. */
export const STATUS_SOUNDS: Partial<Record<StatusName, SoundId>> = { stunned: "daze", staggered: "daze", rooted: "roots" };

/** What a foot lands on. */
export type Surface = "grass" | "stone" | "wood" | "water";

export const STEP_SOUNDS: Record<Surface, SoundId> = {
  grass: "step.grass",
  stone: "step.stone",
  wood: "step.wood",
  water: "step.water",
};
