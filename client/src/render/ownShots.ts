import type { ProjectileKind } from "../protocol/ProjectileKind";

/** How far in front of the character projectiles appear: MUZZLE in crates/game/src/world/combat.rs. */
export const MUZZLE = 0.8;
/** A predicted shot the server has not claimed by now fades away. */
export const ORPHAN_SECONDS = 0.3;
export const FADE_SECONDS = 0.15;
/** A claimed shot slides onto the server's path over this long. */
export const ADOPT_SECONDS = 0.08;
/** The server's shot must fly within this angle (radians) of a predicted one to claim it. */
export const MATCH_ANGLE = 0.35;

/** Directions of a volley's projectiles, fanned as World::apply fires Effect::Shots. */
export function volleyDirs(facing: number, count: number, spread: number): { x: number; z: number }[] {
  return Array.from({ length: count }, (_, i) => {
    const offset = count > 1 ? -spread + (2 * spread * i) / (count - 1) : 0;
    return { x: Math.sin(facing + offset), z: Math.cos(facing + offset) };
  });
}

/** A predicted shot waiting for the server's. */
export interface Waiting {
  kind: ProjectileKind;
  dirX: number;
  dirZ: number;
  /** Its move was refused; it only fades. */
  dropped: boolean;
}

/**
 * The waiting shot a server shot of `kind` flying along (dirX, dirZ) claims: the same kind,
 * closest in direction and within MATCH_ANGLE, the oldest on a tie; -1 for none.
 */
export function matchShot(waiting: readonly Waiting[], kind: ProjectileKind, dirX: number, dirZ: number): number {
  let best = -1;
  let bestAngle = Number.POSITIVE_INFINITY;
  waiting.forEach((w, i) => {
    if (w.dropped || w.kind !== kind) return;
    const angle = Math.acos(Math.max(-1, Math.min(1, w.dirX * dirX + w.dirZ * dirZ)));
    if (angle <= MATCH_ANGLE && angle < bestAngle) {
      best = i;
      bestAngle = angle;
    }
  });
  return best;
}
