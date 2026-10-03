import { describe, expect, it } from "vitest";
import { type MoveEnv, Predictor, sanitizeDir, stepPosition } from "./prediction";

function field(radius: number, extra: Partial<MoveEnv> = {}): MoveEnv {
  return { radius, playerRadius: 0.5, colliders: [], creeks: [], wadeHalfWidth: 3.5, wadeSpeedFactor: 0.55, ...extra };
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
});

describe("Predictor", () => {
  it("applies inputs locally with increasing sequence numbers", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    expect(p.applyLocal(1, 0)).toBe(1);
    expect(p.applyLocal(1, 0)).toBe(2);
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
});
