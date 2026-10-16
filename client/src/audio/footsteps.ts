import { STEP_SOUNDS, type Surface } from "../feel/sounds";
import type { WorldData } from "../protocol/WorldData";
import { onBridge } from "../world/bridges";
import { cryptRoom } from "../world/crypt";
import { distToCreeks } from "../world/math";
import { inRoom } from "../world/tavern";
import type { SoundId } from "./ids";

/** Seconds between a runner's steps: the medium rig's Running_A takes two in 0.8 s. */
export const STEP_SECONDS = 0.4;
/** The large rig's Running_A takes 1.07 s. */
export const BIG_STEP_SECONDS = 0.53;
/** A big monster's steps play this much slower, so they sound heavier. */
export const BIG_STEP_RATE = 0.8;
/** Fighters farther than this (metres) from the player make no footsteps; the mixer would fade them to a whisper anyway. */
export const STEP_RANGE = 20;
/** A fighter who sets off puts the first foot down this share of a step later. */
const FIRST_STEP = 0.25;

/** What the ground under a foot is made of. */
export type SurfaceMap = Pick<WorldData, "tavern" | "crypt" | "bridges" | "creeks" | "wade_half_width">;

/** What a foot lands on at (x, z): the tavern's (or the Crypt's) boards, a bridge's stones, a creek's water, or grass. */
export function surfaceAt(map: SurfaceMap, x: number, z: number): Surface {
  if (inRoom(map.tavern, x, z) || cryptRoom(map.crypt, x, z) !== null) return "wood";
  if (onBridge(map.bridges, x, z)) return "stone";
  if (distToCreeks(map.creeks, x, z) < map.wade_half_width) return "water";
  return "grass";
}

/** The footstep for a foot put down at (x, z). */
export function stepSound(map: SurfaceMap, x: number, z: number): SoundId {
  return STEP_SOUNDS[surfaceAt(map, x, z)];
}

/** When each moving fighter puts a foot down. */
export class Footsteps {
  /** Seconds since each moving fighter's last step. */
  private clocks = new Map<number, number>();

  /** Whether `id`, moving (or not) for `dt` more seconds, puts a foot down now; steps come every `interval` seconds. */
  step(id: number, moving: boolean, dt: number, interval: number): boolean {
    if (!moving) {
      this.clocks.delete(id);
      return false;
    }
    const t = (this.clocks.get(id) ?? interval * (1 - FIRST_STEP)) + dt;
    if (t < interval) {
      this.clocks.set(id, t);
      return false;
    }
    // After a long frame, start the next step afresh rather than owe a flurry of them.
    const rest = t - interval;
    this.clocks.set(id, rest < interval ? rest : 0);
    return true;
  }

  forget(id: number): void {
    this.clocks.delete(id);
  }
}
