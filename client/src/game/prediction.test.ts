import { describe, expect, it } from "vitest";
import { Predictor, sanitizeDir, stepPosition } from "./prediction";

describe("stepPosition", () => {
  it("moves at speed along an axis", () => {
    const p = stepPosition({ x: 0, z: 0 }, 1, 0, 7, 0.05, 100);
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

  it("clamps to the world", () => {
    expect(stepPosition({ x: 99.9, z: -99.9 }, 1, -1, 100, 1, 100)).toEqual({ x: 100, z: -100 });
  });
});

describe("Predictor", () => {
  it("applies inputs locally with increasing sequence numbers", () => {
    const p = new Predictor(7, 100, 0.05, { x: 0, z: 0 });
    expect(p.applyLocal(1, 0)).toBe(1);
    expect(p.applyLocal(1, 0)).toBe(2);
    expect(p.pos.x).toBeCloseTo(0.7);
  });

  it("keeps the predicted position when the server agrees", () => {
    const p = new Predictor(7, 100, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    p.applyLocal(1, 0);
    p.applyLocal(1, 0);
    p.reconcile({ x: 0.35, z: 0 }, 1);
    expect(p.pos.x).toBeCloseTo(1.05);
  });

  it("replays unacknowledged inputs on top of a server correction", () => {
    const p = new Predictor(7, 100, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    p.applyLocal(1, 0);
    p.reconcile({ x: 5, z: 2 }, 1);
    expect(p.pos.x).toBeCloseTo(5.35);
    expect(p.pos.z).toBeCloseTo(2);
  });

  it("interpolates between the previous and current step for rendering", () => {
    const p = new Predictor(7, 100, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    expect(p.renderPos(0.5).x).toBeCloseTo(0.175);
  });
});
