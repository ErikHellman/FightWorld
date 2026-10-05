import type { Vec2 } from "../../game/prediction";

/** A body faster than this (m/s) is dashing, leaping or knocked back; walking never is. */
export const DUST_MIN_SPEED = 10;
/** Faster than this is a blink or a respawn's jump, not a dash. */
export const DUST_MAX_SPEED = 60;
/** Metres between puffs along a path. */
export const DUST_SPACING = 0.4;
/**
 * Seconds of drawn path a speed is judged over. Two snapshot ticks: snapshots arriving unevenly
 * squeeze single drawn segments of a walk past DUST_MIN_SPEED, but not a tenth of a second of it.
 */
export const DUST_WINDOW = 0.1;
/** A body drawn for less than this has no speed to judge yet. */
const MIN_SPAN = 0.05;

interface Track {
  /** Where the body was drawn over the last DUST_WINDOW, oldest first, by this tracker's clock. */
  seen: { t: number; x: number; z: number }[];
  clock: number;
  /** How far the body has come since its last puff. */
  carry: number;
  dashing: boolean;
}

/** Lays dust along the paths bodies are drawn dashing along, frame by frame. */
export class PathDust {
  private tracks = new Map<number, Track>();

  /** Where to puff dust for `id`, now drawn at `at`, `dt` seconds after the last call. */
  step(id: number, at: Vec2, dt: number): Vec2[] {
    let track = this.tracks.get(id);
    if (!track) {
      track = { seen: [], clock: 0, carry: DUST_SPACING, dashing: false };
      this.tracks.set(id, track);
    }
    const prev = track.seen.at(-1);
    track.clock += Math.max(0, dt);
    track.seen.push({ t: track.clock, x: at.x, z: at.z });
    while (track.seen.length > 2 && track.clock - track.seen[1]!.t >= DUST_WINDOW) track.seen.shift();
    if (!prev || dt <= 0) return [];
    const oldest = track.seen[0]!;
    const span = track.clock - oldest.t;
    const speed = Math.hypot(at.x - oldest.x, at.z - oldest.z) / Math.max(span, 1e-6);
    if (span < MIN_SPAN - 1e-9 || speed < DUST_MIN_SPEED || speed > DUST_MAX_SPEED) {
      // A body that is not dashing starts its next dash with a puff where it stands.
      track.carry = DUST_SPACING;
      track.dashing = false;
      return [];
    }
    // A dash is only recognised once it has gone on a moment: lay its start from where it began.
    const from = track.dashing ? prev : oldest;
    track.dashing = true;
    const dx = at.x - from.x;
    const dz = at.z - from.z;
    const d = Math.hypot(dx, dz);
    // Stopped dead inside the window: nothing to lay this frame.
    if (d < 1e-6) return [];
    const points: Vec2[] = [];
    let lastPuff = -track.carry;
    for (let s = DUST_SPACING - track.carry; s <= d + 1e-9; s += DUST_SPACING) {
      points.push({ x: from.x + (dx * s) / d, z: from.z + (dz * s) / d });
      lastPuff = s;
    }
    track.carry = d - lastPuff;
    return points;
  }

  forget(id: number): void {
    this.tracks.delete(id);
  }
}
