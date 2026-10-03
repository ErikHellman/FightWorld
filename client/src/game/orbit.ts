import type { Vec2 } from "./prediction";

/** How far the follow camera sits from the player at zoom 1. */
export const DISTANCE = Math.hypot(26, 28);
/** Elevation above the horizon, in radians. The default is the original fixed camera. */
export const DEFAULT_PITCH = Math.atan2(26, 28);
export const MIN_PITCH = (30 * Math.PI) / 180;
export const MAX_PITCH = (70 * Math.PI) / 180;
/** Radians per pixel of mouse movement. */
export const TURN_SPEED = 0.005;

/** The camera's direction around the player. Yaw 0 looks along -Z. */
export class Orbit {
  yaw = 0;
  pitch = DEFAULT_PITCH;

  /** Mouse right turns the view right; mouse up tilts it towards the horizon. */
  turn(dx: number, dy: number): void {
    this.yaw = (this.yaw - dx * TURN_SPEED) % (2 * Math.PI);
    this.pitch = Math.min(MAX_PITCH, Math.max(MIN_PITCH, this.pitch + dy * TURN_SPEED));
  }
}

/** Camera position relative to the point it looks at. */
export function orbitOffset(yaw: number, pitch: number, distance: number): { x: number; y: number; z: number } {
  const across = Math.cos(pitch) * distance;
  return { x: Math.sin(yaw) * across, y: Math.sin(pitch) * distance, z: Math.cos(yaw) * across };
}

/** Turn a screen-relative direction (-Z is up the screen) into world space. */
export function toWorld(move: Vec2, yaw: number): Vec2 {
  const c = Math.cos(yaw);
  const s = Math.sin(yaw);
  return { x: move.x * c + move.z * s, z: -move.x * s + move.z * c };
}
