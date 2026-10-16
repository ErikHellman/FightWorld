import type { CryptData } from "../protocol/CryptData";
import type { Doorway } from "../protocol/Doorway";

// Mirrors crates/game/src/crypt.rs. Keep them in step.

/** A walled room: its centre, half its width and depth, and half a wall's thickness. */
export interface Room {
  x: number;
  z: number;
  half_width: number;
  half_depth: number;
  wall: number;
}

/** The centre of room `slot`. */
export function cryptCenter(c: CryptData, slot: number): { x: number; z: number } {
  return { x: c.x + (slot % c.columns) * c.spacing, z: c.z + Math.floor(slot / c.columns) * c.spacing };
}

/** The Crypt room (x, z) lies in, or null. */
export function cryptRoom(c: CryptData, x: number, z: number): number | null {
  const col = Math.round((x - c.x) / c.spacing);
  const row = Math.round((z - c.z) / c.spacing);
  if (!(col >= 0 && col < c.columns && row >= 0)) return null;
  const slot = row * c.columns + col;
  if (slot >= c.rooms) return null;
  const centre = cryptCenter(c, slot);
  return Math.abs(x - centre.x) <= c.half_width && Math.abs(z - centre.z) <= c.half_depth ? slot : null;
}

/** Room `slot` as a box, for whatever keeps things inside walls. */
export function cryptBox(c: CryptData, slot: number): Room {
  return { ...cryptCenter(c, slot), half_width: c.half_width, half_depth: c.half_depth, wall: c.wall };
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** Keeps a body of radius `r` off the walls of room `slot`. */
export function keepInCrypt(c: CryptData, slot: number, x: number, z: number, r: number): { x: number; z: number } {
  const centre = cryptCenter(c, slot);
  const reachX = c.half_width - c.wall - r;
  const reachZ = c.half_depth - c.wall - r;
  return { x: clamp(x, centre.x - reachX, centre.x + reachX), z: clamp(z, centre.z - reachZ, centre.z + reachZ) };
}

/** The way out of a Crypt room someone standing at (x, z) is in, if any. The way in is the server's to choose. */
export function cryptExit(c: CryptData, x: number, z: number): Doorway | null {
  const slot = cryptRoom(c, x, z);
  if (slot === null) return null;
  const centre = cryptCenter(c, slot);
  const dx = x - (c.exit.x - c.x + centre.x);
  const dz = z - (c.exit.z - c.z + centre.z);
  return Math.hypot(dx, dz) < c.exit.radius ? c.exit : null;
}
