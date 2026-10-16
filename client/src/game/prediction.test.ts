import { describe, expect, it } from "vitest";
// Written by crates/game/tests/collision.rs (resolve_matches_the_shared_vectors).
import vectors from "../../../crates/game/tests/fixtures/resolve_vectors.json";
import type { WorldData } from "../protocol/WorldData";
import { CRYPT } from "../world/cryptFixture";
import { TAVERN } from "../world/tavernFixture";
import { type MoveEnv, Predictor, moveEnvFromWorld, resolve, sanitizeDir, stepPosition } from "./prediction";

function field(radius: number, extra: Partial<MoveEnv> = {}): MoveEnv {
  return { radius, playerRadius: 0.5, colliders: [], creeks: [], wadeHalfWidth: 3.5, wadeSpeedFactor: 0.55, tavern: TAVERN, crypt: CRYPT, bridges: [], ...extra };
}

describe("stepPosition", () => {
  it("moves at speed along an axis", () => {
    const p = stepPosition(field(100), { x: 0, z: 0 }, 1, 0, 7, 0.05);
    expect(p.x).toBeCloseTo(0.35);
    expect(p.z).toBe(0);
  });

  it("normalises long directions and keeps short ones", () => {
    expect(sanitizeDir(30, 40)).toEqual({ x: 0.6, z: 0.8 });
    expect(sanitizeDir(0.5, 0)).toEqual({ x: 0.5, z: 0 });
  });

  it("ignores non-finite directions", () => {
    expect(sanitizeDir(NaN, 1)).toEqual({ x: 0, z: 0 });
    expect(sanitizeDir(Infinity, 0)).toEqual({ x: 0, z: 0 });
  });

  it("clamps to the world circle", () => {
    const p = stepPosition(field(100), { x: 70, z: 70 }, 1, 1, 100, 1);
    expect(Math.hypot(p.x, p.z)).toBeCloseTo(100);
    expect(p.x).toBeCloseTo(p.z);
  });

  it("colliders block movement", () => {
    const env = field(100, { colliders: [{ x: 0, z: -10, r: 4 }] });
    let p = { x: 0, z: -4.5 };
    for (let i = 0; i < 60; i++) p = stepPosition(env, p, 0, -1, 7, 0.05);
    const gap = Math.hypot(p.x, p.z + 10);
    expect(gap).toBeGreaterThanOrEqual(4.5 - 1e-6);
    expect(gap).toBeLessThan(5);
  });

  it("pushes a player out of a collider centre without NaN", () => {
    const env = field(100, { colliders: [{ x: 3, z: -4, r: 2 }] });
    const p = stepPosition(env, { x: 3, z: -4 }, 0, 0, 7, 0.05);
    expect(Math.hypot(p.x - 3, p.z + 4)).toBeCloseTo(2.5);
  });

  it("wading is slower", () => {
    const env = field(100, {
      creeks: [
        [
          [0, -50],
          [0, 50],
        ],
      ],
    });
    const wet = stepPosition(env, { x: 1, z: 0 }, 1, 0, 7, 0.05);
    expect(wet.x - 1).toBeCloseTo(7 * 0.05 * 0.55);
    const dry = stepPosition(env, { x: 10, z: 0 }, 1, 0, 7, 0.05);
    expect(dry.x - 10).toBeCloseTo(0.35);
  });

  it("nobody wades on a bridge", () => {
    const bridge = { model: 0, x: 0, z: 0, rot: Math.PI / 2, model_rot: 1.047, scale: 6, half_length: 6, half_width: 3, base: 0, rise: 1.5 };
    const env = field(100, { creeks: [[[0, -50], [0, 50]]], bridges: [bridge] });
    const onDeck = stepPosition(env, { x: 1, z: 0 }, 1, 0, 7, 0.05);
    expect(onDeck.x - 1).toBeCloseTo(0.35);
    const beside = stepPosition(env, { x: 1, z: 4 }, 1, 0, 7, 0.05);
    expect(beside.x - 1).toBeCloseTo(7 * 0.05 * 0.55);
  });

  it("the kerb of a bridge stops a step over its side", () => {
    const bridge = { model: 0, x: 0, z: 0, rot: Math.PI / 2, model_rot: 1.047, scale: 6, half_length: 6, half_width: 3, base: 0, rise: 1.5 };
    const env = field(100, { creeks: [[[0, -50], [0, 50]]], bridges: [bridge] });
    // Sideways on the deck: the step is cut short at the kerb.
    const kerb = stepPosition(env, { x: 1, z: -2.9 }, 0, -1, 7, 0.05);
    expect(kerb.x).toBeCloseTo(1);
    expect(kerb.z).toBeCloseTo(-3);
    // Wading toward the bridge: the body meets its side.
    const side = stepPosition(env, { x: 1, z: 3.6 }, 0, -1, 7, 0.05);
    expect(side.z).toBeCloseTo(3.5);
  });
});

describe("Predictor", () => {
  it("applies inputs locally with increasing sequence numbers", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    expect(p.applyLocal(1, 0).seq).toBe(1);
    expect(p.applyLocal(1, 0).seq).toBe(2);
    expect(p.pos.x).toBeCloseTo(0.7);
  });

  it("keeps the predicted position when the server agrees", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    p.applyLocal(1, 0);
    p.applyLocal(1, 0);
    p.reconcile({ x: 0.35, z: 0 }, 1);
    expect(p.pos.x).toBeCloseTo(1.05);
  });

  it("replays unacknowledged inputs on top of a server correction", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    p.applyLocal(1, 0);
    p.reconcile({ x: 5, z: 2 }, 1);
    expect(p.pos.x).toBeCloseTo(5.35);
    expect(p.pos.z).toBeCloseTo(2);
  });

  it("interpolates between the previous and current step for rendering", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    expect(p.renderPos(0.5).x).toBeCloseTo(0.175);
  });

  it("moves at the server's speed factor", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.speedFactor = 0.5;
    p.applyLocal(1, 0);
    expect(p.pos.x).toBeCloseTo(0.175);
    p.speedFactor = 0;
    p.applyLocal(1, 0);
    expect(p.pos.x).toBeCloseTo(0.175);
  });

  it("eases a small server correction in instead of popping", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    const shown = p.renderPos(1).x;
    p.reconcile({ x: 1.35, z: 0 }, 1);
    expect(p.pos.x).toBeCloseTo(1.35);
    expect(p.renderPos(1).x).toBeCloseTo(shown);
    p.decay(0.05);
    const easing = p.renderPos(1).x;
    expect(easing).toBeGreaterThan(shown);
    expect(easing).toBeLessThan(1.35);
    p.decay(2);
    expect(p.renderPos(1).x).toBeCloseTo(1.35, 3);
  });

  it("snaps to a large correction such as a respawn", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    p.reconcile({ x: 60, z: -40 }, 1);
    expect(p.renderPos(1)).toEqual({ x: 60, z: -40 });
    expect(p.renderPos(0)).toEqual({ x: 60, z: -40 });
  });

  it("does not drift when the server agrees", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    p.reconcile({ x: 0.35, z: 0 }, 1);
    expect(p.renderPos(1).x).toBeCloseTo(0.35);
    expect(p.renderPos(0).x).toBeCloseTo(0);
  });
});

describe("agreement with the server", () => {
  it("resolves collisions exactly as the Rust ColliderGrid does", () => {
    const circles = vectors.circles.map(([x, z, r]) => ({ x, z, r }));
    expect(vectors.queries.length).toBeGreaterThan(30);
    for (const [x, z, r, ex, ez] of vectors.queries) {
      const p = resolve(circles, x, z, r);
      expect(p.x).toBeCloseTo(ex, 4);
      expect(p.z).toBeCloseTo(ez, 4);
    }
  });

  it("keeps every solid placement, in placement order, including the forest wall", () => {
    const placement = (x: number, collider: number) => ({ model: 0, x, z: 0, rot: 0, scale: 1, collider });
    const world = {
      radius: 250,
      player_radius: 0.5,
      creeks: [],
      wade_half_width: 3.5,
      wade_speed_factor: 0.55,
      tavern: TAVERN,
      placements: [placement(260, 0.8), placement(5, 0), placement(-3, 2), placement(253, 0.6)],
    } as unknown as WorldData;
    expect(moveEnvFromWorld(world).colliders).toEqual([
      { x: 260, z: 0, r: 0.8 },
      { x: -3, z: 0, r: 2 },
      { x: 253, z: 0, r: 0.6 },
    ]);
  });
});

describe("the tavern", () => {
  it("holds a walker in the room instead of the world circle", () => {
    let p = { x: 0, z: 1000 };
    for (let i = 0; i < 100; i++) p = stepPosition(field(250), p, 1, 0, 7, 0.05);
    expect(p).toEqual({ x: 9, z: 1000 });
  });

  it("walks through the entrance and back out, as the server does", () => {
    const p = new Predictor(field(250), 7, 0.05, { x: TAVERN.entrance.x, z: -20.5 });
    p.applyLocal(0, -1);
    expect(p.pos).toEqual({ x: TAVERN.entrance.to_x, z: TAVERN.entrance.to_z });
    const out = new Predictor(field(250), 7, 0.05, { x: 0, z: 994.2 });
    out.applyLocal(0, -1);
    expect(out.pos).toEqual({ x: TAVERN.exit.to_x, z: TAVERN.exit.to_z });
  });

  it("shows a jump through a door at once, not as a streak across the map", () => {
    const p = new Predictor(field(250), 7, 0.05, { x: TAVERN.entrance.x, z: -20.5 });
    p.applyLocal(0, -1);
    expect(p.renderPos(0)).toEqual({ x: TAVERN.entrance.to_x, z: TAVERN.entrance.to_z });
  });

  it("replays a door the server has not seen yet", () => {
    const p = new Predictor(field(250), 7, 0.05, { x: TAVERN.entrance.x, z: -20.5 });
    p.applyLocal(0, -1);
    p.reconcile({ x: TAVERN.entrance.x, z: -20.5 }, 0);
    expect(p.pos).toEqual({ x: TAVERN.entrance.to_x, z: TAVERN.entrance.to_z });
  });
});

describe("the crypt", () => {
  it("holds a walker in its room instead of the world circle", () => {
    let p = { x: 2200, z: 200 };
    for (let i = 0; i < 100; i++) p = stepPosition(field(250), p, 1, 1, 7, 0.05);
    expect(p).toEqual({ x: 2209, z: 213 });
  });

  it("walks out of any room into the graveyard, but leaves the way in to the server", () => {
    const out = new Predictor(field(250), 7, 0.05, { x: 2600, z: -11.8 });
    out.applyLocal(0, -1);
    expect(out.pos).toEqual({ x: CRYPT.exit.to_x, z: CRYPT.exit.to_z });
    const knock = new Predictor(field(250), 7, 0.05, { x: CRYPT.entrance.x, z: CRYPT.entrance.z + 0.5 });
    knock.applyLocal(0, -1);
    expect(knock.pos.z).toBeCloseTo(CRYPT.entrance.z + 0.15);
    knock.reconcile({ x: 2000, z: -10.5 }, 1);
    expect(knock.renderPos(1)).toEqual({ x: 2000, z: -10.5 });
  });
});
