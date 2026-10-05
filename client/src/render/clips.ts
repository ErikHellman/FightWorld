import type * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import type { Anim } from "../protocol/Anim";

export type Rig = "medium" | "large";

export const IDLE = "Idle_A";
export const RUN = "Running_A";
export const DEATH = "Death_A";

/** Death clips; Rig_Large has only the first. */
export const DEATHS = ["Death_A", "Death_B"];
/** Getting up out of the ground; Rig_Medium only. */
export const SPAWN = "Spawn_Ground";

/** Hit reactions, present on both rigs; `Hit_B` is used too where the rig has it. */
export const HIT_CLIPS = ["Hit_A", "Melee_Block_Hit"];

/** Rig_Medium clip for each action: every player and most monsters. */
export const MEDIUM_ACTIONS: Record<Anim, string> = {
  Slash: "Melee_1H_Attack_Slice_Diagonal",
  Chop: "Melee_1H_Attack_Chop",
  Spin: "Melee_2H_Attack_Spin",
  Stab: "Melee_1H_Attack_Stab",
  Block: "Melee_Block",
  Bow: "Ranged_Bow_Release",
  Gun: "Ranged_2H_Shoot",
  Cast: "Ranged_Magic_Shoot",
  CastLong: "Ranged_Magic_Spellcasting",
  Throw: "Throw",
  Dodge: "Dodge_Forward",
};

/** Rig_Large has only melee clips. Large monsters only swing, so the rest borrow the nearest fit. */
export const LARGE_ACTIONS: Record<Anim, string> = {
  Slash: "Melee_1H_Slash",
  Chop: "Melee_2H_Attack",
  Spin: "Melee_2H_Slam",
  Stab: "Melee_1H_Stab",
  Block: "Melee_Block",
  Bow: "Melee_Unarmed_Punch",
  Gun: "Melee_Unarmed_Punch",
  Cast: "Melee_Unarmed_Punch",
  CastLong: "Melee_2H_Slam",
  Throw: "Melee_Unarmed_Punch",
  Dodge: "Melee_Block",
};

/** Every clip a view with these actions plays. */
export function requiredClips(actions: Record<Anim, string>): string[] {
  return [IDLE, RUN, DEATH, ...HIT_CLIPS, ...Object.values(actions)];
}

/** The clips in some animation files, by name. Fails loudly if any of `required` is missing. */
export async function loadClips(
  paths: string[],
  loader: GLTFLoader,
  required: string[],
): Promise<Map<string, THREE.AnimationClip>> {
  const files = await Promise.all(paths.map((path) => loader.loadAsync(`/assets/${path}`)));
  const clips = new Map<string, THREE.AnimationClip>();
  for (const file of files) {
    for (const clip of file.animations) clips.set(clip.name, clip);
  }
  const missing = required.filter((name) => !clips.has(name));
  if (missing.length > 0) throw new Error(`Animation clips not found in imported assets: ${missing.join(", ")}`);
  return clips;
}

/**
 * Where the blow lands in each action clip, as a fraction of its length. Looks only, judged by
 * eye: the server decides when a move takes effect, and the clip is paced to agree.
 */
export const CONTACT: Record<string, number> = {
  Melee_1H_Attack_Slice_Diagonal: 0.4,
  Melee_1H_Attack_Chop: 0.45,
  Melee_2H_Attack_Spin: 0.45,
  Melee_1H_Attack_Stab: 0.4,
  Melee_Block: 0.3,
  Ranged_Bow_Release: 0.25,
  Ranged_2H_Shoot: 0.2,
  Ranged_Magic_Shoot: 0.35,
  Ranged_Magic_Spellcasting: 0.5,
  Throw: 0.45,
  Dodge_Forward: 0.15,
  Dodge_Backward: 0.15,
  Dodge_Left: 0.15,
  Dodge_Right: 0.15,
  Melee_1H_Slash: 0.45,
  Melee_2H_Attack: 0.5,
  Melee_2H_Slam: 0.55,
  Melee_1H_Stab: 0.4,
  Melee_Unarmed_Punch: 0.4,
};
export const DEFAULT_CONTACT = 0.4;
/** Clips never play slower or faster than this. */
export const MIN_RATE = 0.5;
export const MAX_RATE = 4;
/** A phase shorter than this is too short to pace on its own. */
const MIN_PHASE = 0.05;

/** How fast an action clip plays before and after its contact frame (clip seconds in). */
export interface Pace {
  before: number;
  after: number;
  contactAt: number;
}

/**
 * Paces a clip of `duration` seconds whose blow is `contact` of the way in, so the blow shows
 * `hitAt` seconds after the start and the clip ends at `lock`. Without room for two phases the
 * whole clip plays evenly over the lock.
 */
export function actionPace(duration: number, contact: number, hitAt: number, lock: number): Pace {
  const contactAt = duration * contact;
  const fit = (clipSeconds: number, seconds: number) => Math.min(MAX_RATE, Math.max(MIN_RATE, clipSeconds / seconds));
  if (hitAt < MIN_PHASE || lock - hitAt < MIN_PHASE) {
    const rate = fit(duration, Math.max(lock, MIN_PHASE));
    return { before: rate, after: rate, contactAt };
  }
  return { before: fit(contactAt, hitAt), after: fit(duration - contactAt, lock - hitAt), contactAt };
}

/** The roll clips, by direction relative to where the body faces. */
export const DODGE_CLIPS = {
  forward: "Dodge_Forward",
  backward: "Dodge_Backward",
  left: "Dodge_Left",
  right: "Dodge_Right",
} as const;

/** Rig_Medium clips beyond its action table. */
export const MEDIUM_EXTRAS: string[] = [DODGE_CLIPS.backward, DODGE_CLIPS.left, DODGE_CLIPS.right, "Death_B", SPAWN];

/** The roll clip for rolling along (dirX, dirZ) while facing `facing` (0 looks along +Z). */
export function dodgeClip(dirX: number, dirZ: number, facing: number): string {
  const fx = Math.sin(facing);
  const fz = Math.cos(facing);
  const ahead = dirX * fx + dirZ * fz;
  // The body's right hand: facing +Z, it is toward -X.
  const right = -dirX * fz + dirZ * fx;
  if (Math.abs(ahead) >= Math.abs(right)) return ahead >= 0 ? DODGE_CLIPS.forward : DODGE_CLIPS.backward;
  return right > 0 ? DODGE_CLIPS.right : DODGE_CLIPS.left;
}
