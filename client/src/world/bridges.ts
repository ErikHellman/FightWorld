import type { Bridge } from "../protocol/Bridge";

// Mirrors crates/game/src/bridges.rs. Keep them in step.

/** How far along a bridge from its middle (x, z) lies, and how far to the side. */
function local(b: Bridge, x: number, z: number): { along: number; across: number } {
  const dx = Math.sin(b.rot);
  const dz = Math.cos(b.rot);
  const px = x - b.x;
  const pz = z - b.z;
  return { along: px * dx + pz * dz, across: px * dz - pz * dx };
}

function covers(b: Bridge, x: number, z: number): boolean {
  const { along, across } = local(b, x, z);
  return Math.abs(along) <= b.half_length && Math.abs(across) <= b.half_width;
}

/** Whether (x, z) is on a bridge, where nobody wades. */
export function onBridge(bridges: Bridge[], x: number, z: number): boolean {
  return bridges.some((b) => covers(b, x, z));
}

/** The height of the deck under (x, z), or null off every bridge. */
export function deckHeight(bridges: Bridge[], x: number, z: number): number | null {
  const b = bridges.find((b) => covers(b, x, z));
  if (!b) return null;
  const t = local(b, x, z).along / b.half_length;
  return b.base + b.rise * (1 - t ** 4);
}
