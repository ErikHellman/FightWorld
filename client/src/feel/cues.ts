import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { SkillRef } from "../protocol/SkillRef";
import type { FxId } from "./fx";

/** How a move feels when it lands. */
export interface Feel {
  /** Camera trauma added when a heavy hit of this move involves the player (0 to 1). */
  shake: number;
  /** Seconds both fighters' animations hold when a hit involving the player lands. */
  hitStop: number;
}

export const LIGHT: Feel = { shake: 0, hitStop: 0.05 };
export const HEAVY: Feel = { shake: 0.35, hitStop: 0.09 };
/** A boss's slam: felt by players nearby, not only by the one it hits. */
export const SLAM: Feel = { shake: 0.6, hitStop: 0.09 };
/** Cues this strong shake every player within `SLAM_RADIUS`. */
export const BOSS_SHAKE = SLAM.shake;

/** How a move looks and feels. Looks only: the server decides what a move does. */
export interface SkillCue extends Feel {
  /** Draw the move's area on the ground over its wind-up. */
  telegraph: boolean;
  /** Played where the maker stands, the way it faces, when the wind-up ends. */
  cast: FxId | null;
  /** Played on each fighter a hit of the move strikes. */
  hit: FxId | null;
  /** Played where an area burst of the move goes off. */
  burst: FxId | null;
  /** Played where the maker is drawn a moment after the move goes off: a teleport's arrival. */
  end: FxId | null;
  /** Tints those it hits for a moment. */
  tint: { color: number; seconds: number } | null;
}

function move(feel: Feel, look: Partial<Omit<SkillCue, keyof Feel>> = {}): SkillCue {
  return { ...feel, telegraph: false, cast: null, hit: null, burst: null, end: null, tint: null, ...look };
}

/** For a move nobody knows: light, and nothing to see but the shared fallbacks. */
export const DEFAULT_CUE = move(LIGHT);
const SWING = move(LIGHT, { cast: "swipe", hit: "hit-blade" });
const AXE = move(LIGHT, { cast: "swipe", hit: "hit-blunt" });
/** A shot's look comes from its projectile. */
const SHOT = move(LIGHT);
const DODGE = move(LIGHT, { cast: "dodge-dust" });
/** A heavy move whose look is its projectile, or that never shows (a monster with no special). */
const BIG = move(HEAVY, { telegraph: true });
const HEAVY_SWING = move(HEAVY, { telegraph: true, cast: "swipe", hit: "hit-heavy" });
const FROST = { color: 0x7fc8ff, seconds: 1.2 };

type Kit = readonly [SkillCue, SkillCue, SkillCue, SkillCue, SkillCue];

/** Attack, skills 1-3 and dodge for each class; heavy exactly where crates/game marks a move heavy. */
export const CLASS_CUES: Record<ClassId, Kit> = {
  Knight: [
    SWING,
    move(HEAVY, { telegraph: true, hit: "shield-flash" }),
    move(HEAVY, { telegraph: true, burst: "whirlwind" }),
    move(LIGHT, { cast: "block-raise" }),
    DODGE,
  ],
  Barbarian: [
    AXE,
    move(HEAVY, { telegraph: true, burst: "leap-crater" }),
    move(HEAVY, { telegraph: true, burst: "spin" }),
    move(LIGHT, { cast: "war-cry" }),
    DODGE,
  ],
  Rogue: [SWING, move(HEAVY, { telegraph: true, cast: "dash-stab", hit: "hit-blade" }), move(LIGHT, { cast: "smoke" }), SHOT, DODGE],
  Ranger: [SHOT, move(HEAVY, { telegraph: true, cast: "power-shot", hit: "hit-pierce" }), SHOT, move(LIGHT, { burst: "trap-snap" }), DODGE],
  Engineer: [SHOT, SHOT, BIG, move(LIGHT, { cast: "field-repair" }), DODGE],
  Mage: [
    SHOT,
    BIG,
    move(HEAVY, { telegraph: true, burst: "frost-ring", hit: "frost-hit", tint: FROST }),
    move(LIGHT, { cast: "blink", end: "blink" }),
    DODGE,
  ],
  Druid: [SHOT, SHOT, SHOT, move(LIGHT, { cast: "bloom" }), DODGE],
};

export const MONSTER_CUES: Record<MonsterKind, { attack: SkillCue; special: SkillCue }> = {
  SkeletonMinion: { attack: SWING, special: BIG },
  SkeletonRogue: { attack: SWING, special: BIG },
  SkeletonWarrior: { attack: SWING, special: move(HEAVY, { telegraph: true, cast: "swipe", hit: "shield-flash" }) },
  SkeletonMage: { attack: SHOT, special: BIG },
  Necromancer: {
    attack: SHOT,
    special: move(HEAVY, { telegraph: true, burst: "chill-ring", hit: "frost-hit", tint: { color: 0x7fd6c8, seconds: 1.2 } }),
  },
  SkeletonGolem: { attack: HEAVY_SWING, special: move(SLAM, { telegraph: true, burst: "slam" }) },
  OrcRaider: { attack: AXE, special: BIG },
  OrcBrute: { attack: HEAVY_SWING, special: move(HEAVY, { telegraph: true, cast: "stomp", hit: "hit-blunt" }) },
  PlantWarrior: { attack: SWING, special: BIG },
  Werewolf: { attack: move(LIGHT, { cast: "swipe", hit: "hit-claw" }), special: move(HEAVY, { telegraph: true, hit: "hit-claw" }) },
  BlackKnight: { attack: HEAVY_SWING, special: move(SLAM, { telegraph: true, burst: "dark-whirl" }) },
};

/** The cue for a move; the default when the move is unknown. */
export function skillCue(ref: SkillRef | null): SkillCue {
  if (!ref) return DEFAULT_CUE;
  if (ref.type === "Class") return CLASS_CUES[ref.class]?.[ref.slot] ?? DEFAULT_CUE;
  const cues = MONSTER_CUES[ref.kind];
  if (!cues) return DEFAULT_CUE;
  return ref.special ? cues.special : cues.attack;
}
