import type { Room } from "../world/crypt";
import type { Vec2 } from "./prediction";

/** How far the chase camera sits from the point it looks at, at zoom 1. */
export const DISTANCE = 9;
/** The camera looks at a point this far above the player's feet, so the crosshair floats over the head. */
export const LOOK_HEIGHT = 2.4;
/** Elevation above the horizon, in radians; below zero the camera looks up from beneath the target. */
export const DEFAULT_PITCH = (18 * Math.PI) / 180;
export const MIN_PITCH = (-15 * Math.PI) / 180;
export const MAX_PITCH = (65 * Math.PI) / 180;
/** Radians per pixel of mouse movement. */
export const TURN_SPEED = 0.0025;
/** The camera never sinks closer than this to the ground beneath it. */
export const GROUND_CLEARANCE = 0.5;

/** The camera's direction around the player. Yaw 0 looks along -Z. */
export class Orbit {
  yaw = 0;
  pitch = DEFAULT_PITCH;

  /** Mouse right turns the view right; mouse up lowers the camera to look up. */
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

/** The horizontal direction the camera looks in, which is where the crosshair points. */
export function forward(yaw: number): Vec2 {
  return toWorld({ x: 0, z: -1 }, yaw);
}

/**
 * The aim for this step: the camera's direction while the player moves or acts, otherwise
 * the last aim, so an idle character can be looked at from any side.
 */
export function nextAim(prev: Vec2, yaw: number, active: boolean): Vec2 {
  return active ? forward(yaw) : prev;
}

/** The camera's height, lifted clear of the ground at its own position. */
export function aboveGround(y: number, ground: number): number {
  return Math.max(y, ground + GROUND_CLEARANCE);
}

/** Never pull the camera closer than this share of its distance, even with the player against a wall. */
const MIN_FIT = 0.1;

/**
 * The share of the camera's horizontal offset (ox, oz) from a player at (x, z) that keeps it inside
 * a room's walls (the tavern's, or a Crypt room's), `margin` short of them: 1 when it already is.
 */
export function roomFit(t: Room, x: number, z: number, ox: number, oz: number, margin: number): number {
  let fit = 1;
  const limit = (pos: number, offset: number, centre: number, half: number) => {
    const reach = half - margin;
    if (offset > 0 && pos + offset > centre + reach) fit = Math.min(fit, (centre + reach - pos) / offset);
    if (offset < 0 && pos + offset < centre - reach) fit = Math.min(fit, (centre - reach - pos) / offset);
  };
  limit(x, ox, t.x, t.half_width);
  limit(z, oz, t.z, t.half_depth);
  return Math.max(MIN_FIT, fit);
}
