export function smoothstep(lo: number, hi: number, v: number): number {
  const t = Math.min(1, Math.max(0, (v - lo) / (hi - lo)));
  return t * t * (3 - 2 * t);
}

function distToSegment(px: number, pz: number, ax: number, az: number, bx: number, bz: number): number {
  const dx = bx - ax;
  const dz = bz - az;
  const len2 = dx * dx + dz * dz;
  const t = len2 < 1e-12 ? 0 : Math.min(1, Math.max(0, ((px - ax) * dx + (pz - az) * dz) / len2));
  return Math.hypot(px - (ax + dx * t), pz - (az + dz * t));
}

/** Distance to the nearest creek centreline, or Infinity when there are none. */
export function distToCreeks(creeks: [number, number][][], x: number, z: number): number {
  let best = Infinity;
  for (const creek of creeks) {
    for (let i = 0; i + 1 < creek.length; i++) {
      best = Math.min(best, distToSegment(x, z, creek[i][0], creek[i][1], creek[i + 1][0], creek[i + 1][1]));
    }
  }
  return best;
}
