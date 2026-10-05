import type { Vec2 } from "../../game/prediction";

/** A body faster than this (m/s) is dashing, leaping or knocked back; walking never is. */
export const DUST_MIN_SPEED = 10;
/** Faster than this is a blink or a respawn's jump, not a dash. */
export const DUST_MAX_SPEED = 60;
/** Metres between puffs along a path. */
export const DUST_SPACING = 0.4;

/** Lays dust along the paths bodies are drawn dashing along, frame by frame. */
export class PathDust {
  /** Where each body was last frame, and how far it has come since its last puff. */
  private last = new Map<number, { x: number; z: number; carry: number }>();

  /** Where to puff dust for `id`, now drawn at `at`, `dt` seconds after the last call. */
  step(id: number, at: Vec2, dt: number): Vec2[] {
    const prev = this.last.get(id);
    // A body that is not dashing starts its next dash with a puff where it stands.
    const next = { x: at.x, z: at.z, carry: DUST_SPACING };
    this.last.set(id, next);
    if (!prev || dt <= 0) return [];
    const dx = at.x - prev.x;
    const dz = at.z - prev.z;
    const d = Math.hypot(dx, dz);
    const speed = d / dt;
    if (speed < DUST_MIN_SPEED || speed > DUST_MAX_SPEED) return [];
    const points: Vec2[] = [];
    let lastPuff = -prev.carry;
    for (let s = DUST_SPACING - prev.carry; s <= d + 1e-9; s += DUST_SPACING) {
      points.push({ x: prev.x + (dx * s) / d, z: prev.z + (dz * s) / d });
      lastPuff = s;
    }
    next.carry = d - lastPuff;
    return points;
  }

  forget(id: number): void {
    this.last.delete(id);
  }
}
