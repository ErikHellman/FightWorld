import { describe, expect, it } from "vitest";
import { PathDust } from "./pathDust";

const zs = (points: { x: number; z: number }[]) => points.map((p) => p.z);

describe("PathDust", () => {
  it("lays nothing for a walk", () => {
    const dust = new PathDust();
    dust.step(1, { x: 0, z: 0 }, 1 / 60);
    expect(dust.step(1, { x: 0, z: 7 / 60 }, 1 / 60)).toEqual([]);
  });

  it("puffs every 0.4 m along a dash, from where it starts", () => {
    const dust = new PathDust();
    dust.step(1, { x: 0, z: 0 }, 0.05);
    expect(zs(dust.step(1, { x: 0, z: 1.25 }, 0.05))).toEqual([0, expect.closeTo(0.4), expect.closeTo(0.8), expect.closeTo(1.2)]);
    expect(zs(dust.step(1, { x: 0, z: 2.5 }, 0.05))).toEqual([expect.closeTo(1.6), expect.closeTo(2.0), expect.closeTo(2.4)]);
  });

  it("lays nothing for a blink or a respawn's jump", () => {
    const dust = new PathDust();
    dust.step(1, { x: 0, z: 0 }, 0.05);
    expect(dust.step(1, { x: 0, z: 9 }, 0.05)).toEqual([]);
  });

  it("starts afresh after a pause, and for a body it has forgotten", () => {
    const dust = new PathDust();
    dust.step(1, { x: 0, z: 0 }, 0.05);
    dust.step(1, { x: 0, z: 1.1 }, 0.05);
    dust.step(1, { x: 0, z: 1.15 }, 0.05);
    expect(zs(dust.step(1, { x: 0, z: 2.15 }, 0.05))[0]).toBeCloseTo(1.15);
    dust.forget(1);
    expect(dust.step(1, { x: 0, z: 9 }, 0.05)).toEqual([]);
  });
});
