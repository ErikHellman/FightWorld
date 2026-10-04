import * as THREE from "three";

/** How long a hit flash lasts, in seconds. */
export const FLASH_SECONDS = 0.08;

/** Bones above the hips, by the names GLTFLoader gives them (dots removed). */
const UPPER_BONES = ["spine", "chest", "head", "upperarm", "lowerarm", "wrist", "hand"];

/** Whether an animation track moves a bone above the hips. */
export function isUpperBody(trackName: string): boolean {
  const bone = trackName.split(".")[0] ?? "";
  return UPPER_BONES.some((prefix) => bone.startsWith(prefix));
}

/** The clip's upper-body motion as a change from its first frame, to play on top of whatever else runs. */
export function upperBodyAdditive(clip: THREE.AnimationClip): THREE.AnimationClip {
  const tracks = clip.tracks.filter((t) => isUpperBody(t.name)).map((t) => t.clone());
  const upper = new THREE.AnimationClip(`${clip.name}_upper`, clip.duration, tracks);
  return THREE.AnimationUtils.makeClipAdditive(upper);
}

/** Splits a frame's `dt` between holding still (hit-stop) and playing on. */
export function consumeFreeze(frozen: number, dt: number): { frozen: number; play: number } {
  const held = Math.min(frozen, dt);
  return { frozen: frozen - held, play: dt - held };
}

/** Flash brightness with `left` seconds of the flash to go. */
export function flashLevel(left: number): number {
  return Math.max(0, Math.min(1, left / FLASH_SECONDS));
}

/** The emissive part of a material. */
export interface Emissive {
  emissive: THREE.Color;
  emissiveIntensity: number;
}

/**
 * Sets `target` to the flash (`color` at `level`) while one runs, and back to the material's
 * own `original` glow once the level reaches 0, so the flash never costs a material its glow.
 */
export function showEmissive(target: Emissive, original: Emissive, color: number, level: number): void {
  if (level > 0) {
    target.emissive.setHex(color);
    target.emissiveIntensity = level;
  } else {
    target.emissive.copy(original.emissive);
    target.emissiveIntensity = original.emissiveIntensity;
  }
}
