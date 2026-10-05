import type { FxId } from "../../feel/fx";
import type { TextureId } from "./textures";

export type Range = readonly [number, number];

/**
 * One part of an effect. `particles` shapes: `ball` bursts every way from the centre, `ring`
 * starts on a circle and flies out, `swirl` starts on a circle and flies round it, `cone` sprays
 * the way the effect faces, `column` rises from a disc.
 */
export type Piece =
  | {
      type: "particles";
      field: "glow" | "dust";
      shape: "ball" | "ring" | "swirl" | "cone" | "column";
      count: number;
      color: number;
      /** Metres from the centre they start at, or the move's own radius. */
      radius: number | "area";
      /** Speed outward (or round, for a swirl), m/s. */
      speed: Range;
      /** Upward speed, m/s. */
      up: Range;
      gravity: number;
      life: Range;
      size: Range;
      /** Metres above the ground they start at. */
      height: number;
      alpha: number;
      /** Metres ahead (along the facing) the effect is centred. */
      forward: number;
    }
  | {
      type: "sprite";
      texture: TextureId;
      color: number;
      count: number;
      /** Metres around the centre the sprites scatter. */
      spread: number;
      size: Range;
      life: number;
      height: number;
      rise: number;
      spin: number;
      forward: number;
      additive: boolean;
    }
  | {
      /** A short-lived ground mark: the move's own area, or a disc. */
      type: "flash";
      shape: "area" | "ring";
      color: number;
      life: number;
      radius: number | "area";
      opacity: number;
    }
  | { type: "beam"; color: number; radius: number; height: number; life: number };

type Particles = Extract<Piece, { type: "particles" }>;
type Sprite = Extract<Piece, { type: "sprite" }>;
type Flash = Extract<Piece, { type: "flash" }>;

const GLOW: Omit<Particles, "shape" | "count" | "color"> = {
  type: "particles",
  field: "glow",
  radius: 0,
  speed: [2, 5],
  up: [0.5, 2],
  gravity: 6,
  life: [0.25, 0.45],
  size: [0.24, 0.05],
  height: 1.1,
  alpha: 1,
  forward: 0,
};
const DUST: Omit<Particles, "shape" | "count" | "color"> = {
  ...GLOW,
  field: "dust",
  speed: [1, 3],
  up: [0.2, 1],
  gravity: 2,
  life: [0.4, 0.7],
  size: [0.4, 1],
  height: 0.15,
  alpha: 0.55,
};
const glow = (shape: Particles["shape"], count: number, color: number, o: Partial<Particles> = {}): Particles => ({
  ...GLOW,
  shape,
  count,
  color,
  ...o,
});
const dust = (shape: Particles["shape"], count: number, color: number, o: Partial<Particles> = {}): Particles => ({
  ...DUST,
  shape,
  count,
  color,
  ...o,
});
const sprite = (texture: TextureId, color: number, o: Partial<Sprite> = {}): Sprite => ({
  type: "sprite",
  texture,
  color,
  count: 1,
  spread: 0,
  size: [0.6, 1.2],
  life: 0.3,
  height: 1.2,
  rise: 0,
  spin: 0,
  forward: 0,
  additive: true,
  ...o,
});
const flash = (shape: Flash["shape"], color: number, o: Partial<Flash> = {}): Flash => ({
  type: "flash",
  shape,
  color,
  life: 0.2,
  radius: "area",
  opacity: 0.8,
  ...o,
});
const beam = (color: number, radius: number, height: number, life: number): Piece => ({ type: "beam", color, radius, height, life });
/** One particle given off by a status, rising (or falling) around the body. */
const wisp = (color: number, up: Range, height: number): Particles =>
  glow("column", 1, color, { radius: 0.5, speed: [0, 0.3], up, gravity: 0, life: [0.5, 0.9], size: [0.2, 0.06], height });

export const RECIPES: Record<FxId, readonly Piece[]> = {
  swipe: [flash("area", 0xffffff, { life: 0.16, opacity: 0.55 })],
  "hit-blade": [glow("ball", 10, 0xfff1c1, { speed: [3, 6], gravity: 9, life: [0.15, 0.3], size: [0.14, 0.02] })],
  "hit-heavy": [glow("ball", 16, 0xffd27a, { speed: [4, 8], gravity: 9, size: [0.2, 0.03] }), dust("ring", 8, 0x9a8468, { radius: 0.4 })],
  "hit-blunt": [dust("ball", 10, 0x8a7458, { height: 0.9, speed: [1.5, 3.5] }), glow("ball", 5, 0xffe2a8)],
  "hit-claw": [
    glow("cone", 10, 0xff6b5b, { speed: [3, 6], up: [0, 1] }),
    sprite("spark", 0xff8a7a, { count: 3, spread: 0.4, size: [0.5, 0.2], life: 0.18 }),
  ],
  "hit-block": [glow("ball", 8, 0xc8d0d8, { speed: [2, 4], size: [0.12, 0.02], life: [0.12, 0.22] })],
  "hit-pierce": [glow("cone", 12, 0xffe08a, { speed: [6, 10], up: [0, 0.5], gravity: 2, size: [0.1, 0.02] })],
  "shield-flash": [sprite("shield", 0xbfe3ff, { size: [1.1, 1.7], life: 0.28, forward: -0.6 }), glow("ball", 12, 0xbfe3ff, { forward: -0.6 })],
  "block-raise": [sprite("shield", 0xbfe3ff, { size: [0.9, 1.3], life: 0.3, forward: 0.8 })],
  "dodge-dust": [dust("ring", 10, 0xb59f7b, { radius: 0.3, speed: [1.5, 3], up: [0.2, 0.8], size: [0.35, 0.9] })],
  "dash-dust": [dust("ball", 3, 0xa89272, { speed: [0.3, 0.9], up: [0.3, 0.8], life: [0.45, 0.75], size: [0.35, 0.85] })],
  whirlwind: [
    glow("swirl", 28, 0xcfe6ff, { radius: "area", speed: [6, 9], up: [0.2, 1], gravity: 1, life: [0.3, 0.45], size: [0.22, 0.05], height: 0.9 }),
    flash("ring", 0xcfe6ff, { life: 0.3, opacity: 0.5 }),
  ],
  spin: [
    glow("swirl", 24, 0xffb067, { radius: "area", speed: [6, 9], up: [0.2, 1], gravity: 1, life: [0.3, 0.45], size: [0.22, 0.05], height: 0.9 }),
    dust("ring", 12, 0x9a8468, { radius: "area" }),
  ],
  "leap-crater": [
    dust("ring", 24, 0x8a6a45, { radius: 0.6, speed: [3, 6], up: [1, 3], gravity: 9, size: [0.4, 1.1] }),
    flash("ring", 0x5a4632, { radius: 1.6, life: 0.9, opacity: 0.6 }),
  ],
  "war-cry": [
    flash("ring", 0xff4a3a, { radius: 4, life: 0.4, opacity: 0.6 }),
    glow("column", 18, 0xff5a3a, { radius: 0.6, speed: [0.5, 1], up: [2, 4], gravity: 0, life: [0.5, 0.8], size: [0.2, 0.05], height: 0.5 }),
  ],
  "dash-stab": [glow("cone", 14, 0xb48cff, { speed: [5, 9], up: [0, 0.5], gravity: 1, size: [0.16, 0.03], forward: 0.5 })],
  smoke: [
    dust("column", 30, 0x8c8c8c, { radius: 1.2, speed: [0.5, 1.5], up: [0.3, 1], gravity: 0, life: [1.2, 1.8], size: [1, 2.2], alpha: 0.7, height: 0.4 }),
  ],
  "power-shot": [
    sprite("spark", 0xffe08a, { size: [0.5, 1.4], life: 0.3, forward: 0.7, height: 1.4 }),
    glow("cone", 10, 0xffe08a, { forward: 0.7, height: 1.4, gravity: 0, up: [-0.2, 0.2] }),
  ],
  "trap-set": [dust("ring", 8, 0x8a6a45, { radius: 0.5, size: [0.3, 0.6] })],
  "trap-snap": [
    dust("ring", 14, 0x4f9a3a, { radius: 1, up: [1, 2.5], gravity: 6, size: [0.3, 0.7], alpha: 0.8 }),
    flash("ring", 0x5a3d1e, { life: 0.5, opacity: 0.55 }),
  ],
  "turret-pop": [dust("ball", 12, 0x8a8f98, { speed: [1, 2.5], height: 0.5 }), glow("ball", 6, 0xffb347, { height: 0.6 })],
  "field-repair": [
    glow("column", 20, 0xffb347, { radius: 0.7, speed: [0.5, 1], up: [1.5, 3], gravity: 0, life: [0.6, 0.9], size: [0.14, 0.04], height: 0.3 }),
    sprite("spark", 0xffd27a, { count: 4, spread: 0.6, size: [0.4, 0.1], life: 0.4 }),
  ],
  blink: [
    glow("ball", 24, 0xb48cff, { speed: [1, 3], up: [0, 1.5], gravity: 0, size: [0.2, 0.04] }),
    dust("ball", 10, 0x8a5ce6, { height: 1, speed: [1.5, 3], up: [0, 0.8], gravity: 0, size: [0.4, 0.9], alpha: 0.35 }),
    sprite("ring", 0xb48cff, { size: [0.4, 2], life: 0.3, height: 1 }),
  ],
  "frost-ring": [
    glow("ring", 36, 0xbfe8ff, { radius: "area", speed: [1, 3], up: [0.5, 1.5], gravity: 4, size: [0.2, 0.05], height: 0.4 }),
    sprite("flake", 0xdff4ff, { count: 8, spread: 2.5, size: [0.4, 0.2], life: 0.7, rise: 0.5, spin: 2, height: 0.8 }),
    flash("ring", 0x9fdcff, { life: 0.5, opacity: 0.6 }),
  ],
  "frost-hit": [glow("ball", 8, 0xbfe8ff, { speed: [1, 2.5], size: [0.16, 0.03] })],
  bloom: [
    sprite("petal", 0x8fe08a, { count: 10, spread: 1, size: [0.35, 0.2], life: 1, rise: 0.8, spin: 3, height: 0.4, additive: false }),
    glow("column", 12, 0x7dff8a, { radius: 0.8, speed: [0.3, 0.6], up: [1, 2], gravity: 0, life: [0.7, 1], size: [0.14, 0.04], height: 0.2 }),
  ],
  "chill-ring": [
    glow("ring", 30, 0x7fd6c8, { radius: "area", speed: [1, 3], up: [0.3, 1.2], gravity: 3, height: 0.4 }),
    flash("ring", 0x3a8f84, { life: 0.5, opacity: 0.6 }),
  ],
  slam: [
    dust("ring", 36, 0x9a8468, { radius: "area", speed: [4, 8], up: [1, 3], gravity: 9, size: [0.5, 1.3] }),
    glow("ring", 12, 0xffd27a, { radius: "area" }),
    flash("ring", 0x5a4632, { life: 0.8, opacity: 0.7 }),
  ],
  stomp: [dust("ring", 20, 0x8a7458, { radius: 1, speed: [3, 6] }), flash("area", 0x5a4632, { life: 0.5, opacity: 0.6 })],
  "dark-whirl": [
    glow("swirl", 30, 0x9b4dff, { radius: "area", speed: [6, 9], up: [0.2, 1], gravity: 1, height: 0.9 }),
    flash("ring", 0x4b1f7a, { life: 0.5, opacity: 0.6 }),
  ],
  "fire-explosion": [
    glow("ball", 40, 0xff7a1a, { speed: [3, 8], up: [1, 4], gravity: 4, life: [0.3, 0.6], size: [0.5, 0.1], height: 0.8 }),
    dust("ball", 16, 0x555555, { speed: [1, 3], up: [1, 2.5], gravity: -0.5, life: [0.8, 1.2], size: [0.8, 1.8], height: 1 }),
    flash("ring", 0xff7a1a, { life: 0.4, opacity: 0.6 }),
  ],
  "bomb-explosion": [
    glow("ball", 30, 0xffd27a, { speed: [4, 9], up: [1, 4], gravity: 6, life: [0.25, 0.5], size: [0.45, 0.08], height: 0.6 }),
    dust("ball", 24, 0x6b6b6b, { speed: [2, 4], up: [1, 3], gravity: 0, life: [0.9, 1.4], size: [1, 2.2], height: 0.6 }),
    flash("ring", 0xffd27a, { life: 0.4, opacity: 0.6 }),
  ],
  "roots-burst": [
    dust("ring", 20, 0x4f7a2a, { radius: "area", up: [1, 3], gravity: 6, size: [0.3, 0.8], alpha: 0.8 }),
    flash("ring", 0x5a3d1e, { life: 0.6, opacity: 0.6 }),
  ],
  "muzzle-smoke": [
    dust("cone", 8, 0x9a9a9a, { height: 1.3, speed: [1, 2.5], up: [0, 0.5], gravity: 0, size: [0.3, 0.8] }),
    glow("cone", 6, 0xffd27a, { height: 1.3, speed: [3, 5], up: [-0.2, 0.2], gravity: 0, life: [0.06, 0.12] }),
  ],
  "muzzle-flash": [
    sprite("spark", 0xffd166, { size: [0.6, 0.2], life: 0.1, height: 1.2 }),
    glow("cone", 5, 0xffd166, { height: 1.2, speed: [3, 5], gravity: 0, life: [0.06, 0.12] }),
  ],
  "arcane-flick": [glow("cone", 6, 0xb48cff, { height: 1.3, speed: [1, 3], gravity: 0, life: [0.15, 0.25] })],
  "fire-flick": [glow("cone", 10, 0xff8c2a, { height: 1.3, speed: [1, 3], up: [0, 1], gravity: -1, life: [0.2, 0.35] })],
  "impact-arrow": [
    dust("ball", 4, 0x9a8468, { height: 1.2, speed: [0.5, 1.5], size: [0.2, 0.5] }),
    glow("ball", 3, 0xfff1c1, { height: 1.2, size: [0.1, 0.02] }),
  ],
  "impact-pellet": [dust("ball", 3, 0x8a8a8a, { height: 1.2, speed: [0.5, 1.2], size: [0.15, 0.4] })],
  "impact-arcane": [
    glow("ball", 12, 0xb48cff, { height: 1.3, speed: [1.5, 3.5], size: [0.18, 0.03] }),
    dust("ball", 4, 0x7a4fd6, { height: 1.3, speed: [0.3, 1], up: [0, 0.5], gravity: 0, size: [0.3, 0.7], alpha: 0.35 }),
  ],
  "impact-fire": [glow("ball", 10, 0xff8c2a, { height: 1.3 })],
  "impact-thorn": [dust("ball", 6, 0x4f9a3a, { height: 1.2, speed: [0.8, 2], size: [0.15, 0.4], alpha: 0.8 })],
  "impact-knife": [glow("ball", 6, 0xe8eef4, { height: 1.2, speed: [2, 4], size: [0.1, 0.02], life: [0.1, 0.2] })],
  heal: [glow("column", 8, 0x7dff8a, { radius: 0.5, speed: [0.2, 0.4], up: [1, 2], gravity: 0, life: [0.5, 0.8], size: [0.14, 0.04], height: 0.5 })],
  "level-up": [
    beam(0xffd166, 0.9, 6, 1.2),
    glow("column", 30, 0xffd166, { radius: 0.9, speed: [0.2, 0.5], up: [2, 5], gravity: 0, life: [0.6, 1.1], size: [0.2, 0.05], height: 0.2 }),
  ],
  respawn: [
    beam(0xcfe9ff, 0.8, 8, 1),
    glow("column", 16, 0xcfe9ff, { radius: 0.8, speed: [0.2, 0.4], up: [2, 4], gravity: 0, life: [0.5, 0.9], size: [0.18, 0.04], height: 0.2 }),
  ],
  shimmer: [wisp(0xfff6d5, [0.2, 0.6], 1)],
  ember: [wisp(0xff5a3a, [0.8, 1.6], 0.6)],
  flake: [wisp(0xdff4ff, [-0.6, -0.3], 2)],
  mote: [wisp(0x7dff8a, [0.6, 1.2], 0.2)],
};

/** What plays for an effect the tables do not know: the shared ring. */
export const FALLBACK: readonly Piece[] = [flash("ring", 0xfff2b0, { life: 0.35, opacity: 0.6 })];
