import type { ProjectileKind } from "../protocol/ProjectileKind";
import type { FxId } from "./fx";

export type ShotLook =
  /** A model from the prop library; `turn` (radians about Y) points its tip along +Z. */
  | { type: "model"; name: string; turn: number }
  | { type: "glow"; color: number; size: number }
  | { type: "box"; color: number; size: readonly [number, number, number] };

/** How a kind of projectile looks in flight, leaving, landing and bursting. */
export interface ProjectileCue {
  look: ShotLook;
  trail: { color: number; width: number; opacity: number } | null;
  /** Turns per second end over end. */
  spin: number;
  /** Played where it leaves, the way it flies. */
  launch: FxId | null;
  /** Played where it stops without bursting. */
  impact: FxId;
  /** Played where it bursts, sized by the burst. */
  burst: FxId | null;
}

export const PROJECTILE_CUES: Record<ProjectileKind, ProjectileCue> = {
  Arrow: {
    look: { type: "model", name: "arrow_bow", turn: 0 },
    trail: { color: 0xffffff, width: 0.05, opacity: 0.35 },
    spin: 0,
    launch: null,
    impact: "impact-arrow",
    burst: null,
  },
  Pellet: { look: { type: "box", color: 0x444444, size: [0.14, 0.14, 0.14] }, trail: null, spin: 0, launch: "muzzle-smoke", impact: "impact-pellet", burst: null },
  Bolt: {
    look: { type: "glow", color: 0x9b6bff, size: 0.45 },
    trail: { color: 0x9b6bff, width: 0.25, opacity: 0.6 },
    spin: 0,
    launch: "arcane-flick",
    impact: "impact-arcane",
    burst: null,
  },
  Fireball: {
    look: { type: "glow", color: 0xff7a1a, size: 0.9 },
    trail: { color: 0xff8c2a, width: 0.5, opacity: 0.7 },
    spin: 0,
    launch: "fire-flick",
    impact: "impact-fire",
    burst: "fire-explosion",
  },
  Thorn: {
    look: { type: "box", color: 0x4f9a3a, size: [0.12, 0.12, 0.7] },
    trail: { color: 0x6fbf4a, width: 0.08, opacity: 0.4 },
    spin: 0,
    launch: null,
    impact: "impact-thorn",
    burst: null,
  },
  Knife: { look: { type: "box", color: 0xcfd6dd, size: [0.06, 0.2, 0.5] }, trail: null, spin: 3, launch: null, impact: "impact-knife", burst: null },
  Bomb: {
    look: { type: "box", color: 0x2b2b2b, size: [0.5, 0.5, 0.5] },
    trail: { color: 0x888888, width: 0.12, opacity: 0.35 },
    spin: 1.5,
    launch: null,
    impact: "impact-pellet",
    burst: "bomb-explosion",
  },
  Roots: {
    look: { type: "box", color: 0x7a5230, size: [0.45, 0.45, 0.45] },
    trail: { color: 0x4f7a2a, width: 0.2, opacity: 0.4 },
    spin: 0.5,
    launch: null,
    impact: "impact-thorn",
    burst: "roots-burst",
  },
  TurretShot: {
    look: { type: "glow", color: 0xffd166, size: 0.3 },
    trail: { color: 0xffd166, width: 0.1, opacity: 0.5 },
    spin: 0,
    launch: "muzzle-flash",
    impact: "impact-pellet",
    burst: null,
  },
};
