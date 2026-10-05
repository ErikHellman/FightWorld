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

/** A colour shown over a body's materials, from 0 (none) to 1. */
export interface Glow {
  color: number;
  level: number;
}

/** How strongly a tint shows when it starts; it fades to nothing over its time. */
export const TINT_LEVEL = 0.6;

/** What a body's emissive shows: a hit flash over a timed tint over its statuses' glow; null for its own. */
export function emissiveFor(flash: Glow | null, tint: Glow | null, status: Glow | null): Glow | null {
  for (const glow of [flash, tint, status]) if (glow && glow.level > 0) return glow;
  return null;
}

export function sameGlow(a: Glow | null, b: Glow | null): boolean {
  return a === b || (a !== null && b !== null && a.color === b.color && a.level === b.level);
}

/** How far a dazed body leans at most, in radians. */
export const WOBBLE = 0.12;

/** How a dazed body leans `t` seconds into its sway, about X and Z. */
export function wobbleAt(t: number): { x: number; z: number } {
  return { x: WOBBLE * 0.6 * Math.sin(t * 7 + 1), z: WOBBLE * Math.sin(t * 9) };
}

export type DeathStyle = "sink" | "dissolve";
/** A fallen player lies still this long, then sinks out of sight over SINK_SECONDS. */
export const SINK_AFTER = 1.8;
export const SINK_SECONDS = 1;
export const SINK_DEPTH = 0.8;
/** A monster's corpse dissolves from DISSOLVE_AFTER over DISSOLVE_SECONDS: gone before the server despawns it. */
export const DISSOLVE_AFTER = 1.4;
export const DISSOLVE_SECONDS = 2;
/** CORPSE_SECONDS in crates/game/src/world/mod.rs. */
export const CORPSE_SECONDS = 4;

/** How far a body has sunk, how opaque it is and how much of it has dissolved. */
export interface Remains {
  sink: number;
  opacity: number;
  dissolve: number;
}

export const STANDING: Remains = { sink: 0, opacity: 1, dissolve: 0 };

/** How a body looks `t` seconds after it fell. */
export function afterDeath(t: number, style: DeathStyle): Remains {
  if (style === "dissolve") return { ...STANDING, dissolve: Math.max(0, Math.min(1, (t - DISSOLVE_AFTER) / DISSOLVE_SECONDS)) };
  const k = Math.max(0, Math.min(1, (t - SINK_AFTER) / SINK_SECONDS));
  return { sink: k * SINK_DEPTH, opacity: 1 - k, dissolve: 0 };
}
