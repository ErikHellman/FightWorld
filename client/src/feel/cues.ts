import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { SkillRef } from "../protocol/SkillRef";

/** How a move feels when it lands. Looks only: the server decides what a move does. */
export interface SkillCue {
  /** Camera trauma added when a heavy hit of this move involves the player (0 to 1). */
  shake: number;
  /** Seconds both fighters' animations hold when a hit involving the player lands. */
  hitStop: number;
}

export const LIGHT: SkillCue = { shake: 0, hitStop: 0.05 };
export const HEAVY: SkillCue = { shake: 0.35, hitStop: 0.09 };
/** A boss's slam: felt by players nearby, not only by the one it hits. */
export const SLAM: SkillCue = { shake: 0.6, hitStop: 0.09 };
/** Cues this strong shake every player within `SLAM_RADIUS`. */
export const BOSS_SHAKE = SLAM.shake;

type Kit = readonly [SkillCue, SkillCue, SkillCue, SkillCue, SkillCue];

/** Attack, skills 1-3 and dodge for each class; mirrors which moves crates/game marks heavy. */
export const CLASS_CUES: Record<ClassId, Kit> = {
  Knight: [LIGHT, HEAVY, HEAVY, LIGHT, LIGHT],
  Barbarian: [LIGHT, HEAVY, HEAVY, LIGHT, LIGHT],
  Rogue: [LIGHT, HEAVY, LIGHT, LIGHT, LIGHT],
  Ranger: [LIGHT, HEAVY, LIGHT, LIGHT, LIGHT],
  Engineer: [LIGHT, LIGHT, HEAVY, LIGHT, LIGHT],
  Mage: [LIGHT, HEAVY, HEAVY, LIGHT, LIGHT],
  Druid: [LIGHT, LIGHT, LIGHT, LIGHT, LIGHT],
};

export const MONSTER_CUES: Record<MonsterKind, { attack: SkillCue; special: SkillCue }> = {
  SkeletonMinion: { attack: LIGHT, special: HEAVY },
  SkeletonRogue: { attack: LIGHT, special: HEAVY },
  SkeletonWarrior: { attack: LIGHT, special: HEAVY },
  SkeletonMage: { attack: LIGHT, special: HEAVY },
  Necromancer: { attack: LIGHT, special: HEAVY },
  SkeletonGolem: { attack: HEAVY, special: SLAM },
  OrcRaider: { attack: LIGHT, special: HEAVY },
  OrcBrute: { attack: HEAVY, special: HEAVY },
  PlantWarrior: { attack: LIGHT, special: HEAVY },
  Werewolf: { attack: LIGHT, special: HEAVY },
  BlackKnight: { attack: HEAVY, special: SLAM },
};

/** The cue for a move; a light one when the move is unknown. */
export function skillCue(ref: SkillRef | null): SkillCue {
  if (!ref) return LIGHT;
  if (ref.type === "Class") return CLASS_CUES[ref.class]?.[ref.slot] ?? LIGHT;
  const cues = MONSTER_CUES[ref.kind];
  if (!cues) return LIGHT;
  return ref.special ? cues.special : cues.attack;
}
