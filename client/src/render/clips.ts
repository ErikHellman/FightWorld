import type * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import type { Anim } from "../protocol/Anim";

export type Rig = "medium" | "large";

export const IDLE = "Idle_A";
export const RUN = "Running_A";
export const DEATH = "Death_A";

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
