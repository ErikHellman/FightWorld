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

/** The point `along` a bridge from its middle and `across` to its side. */
function world(b: Bridge, along: number, across: number): { x: number; z: number } {
  const dx = Math.sin(b.rot);
  const dz = Math.cos(b.rot);
  return { x: b.x + along * dx + across * dz, z: b.z + along * dz - across * dx };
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

/**
 * Where a body of radius `r` moving from (x, z) to (nx, nz) ends up, kept off the sides of every
 * bridge: whoever is on a deck, or in line with it, stays between its kerbs, and whoever is beside
 * it stops against its side. The ends are open.
 */
export function keepOffSides(
  bridges: Bridge[],
  x: number,
  z: number,
  nx: number,
  nz: number,
  r: number,
): { x: number; z: number } {
  for (const b of bridges) {
    const { along, across } = local(b, nx, nz);
    if (Math.abs(along) >= b.half_length) continue;
    const was = local(b, x, z).across;
    if (Math.abs(was) <= b.half_width) {
      if (Math.abs(across) > b.half_width) return world(b, along, Math.sign(across) * b.half_width);
    } else if (Math.abs(across) < b.half_width + r) {
      return world(b, along, Math.sign(was) * (b.half_width + r));
    }
  }
  return { x: nx, z: nz };
}
