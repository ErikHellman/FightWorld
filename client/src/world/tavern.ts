import type { Doorway } from "../protocol/Doorway";
import type { TavernData } from "../protocol/TavernData";

// Mirrors crates/game/src/tavern.rs. Keep them in step.

export function inRoom(t: TavernData, x: number, z: number): boolean {
  return Math.abs(x - t.x) <= t.half_width && Math.abs(z - t.z) <= t.half_depth;
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** Keeps a body of radius `r` off the room's walls. */
export function keepInside(t: TavernData, x: number, z: number, r: number): { x: number; z: number } {
  const reachX = t.half_width - t.wall - r;
  const reachZ = t.half_depth - t.wall - r;
  return { x: clamp(x, t.x - reachX, t.x + reachX), z: clamp(z, t.z - reachZ, t.z + reachZ) };
}

/** The doorway someone standing at (x, z) is in, if any. */
export function passage(t: TavernData, x: number, z: number): Doorway | null {
  for (const door of [t.entrance, t.exit]) {
    if (Math.hypot(x - door.x, z - door.z) < door.radius) return door;
  }
  return null;
}

/** The camera yaw that looks the way a doorway leads (see `forward` in game/orbit.ts). */
export function arrivalYaw(door: Doorway): number {
  return door.to_facing + Math.PI;
}
