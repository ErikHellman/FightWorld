import { describe, expect, it } from "vitest";
import { DEFAULT_PITCH, DISTANCE, MAX_PITCH, MIN_PITCH, Orbit, orbitOffset, toWorld } from "./orbit";

describe("orbitOffset", () => {
  it("starts where the old fixed camera was", () => {
    const o = orbitOffset(0, DEFAULT_PITCH, DISTANCE);
    expect(o.x).toBeCloseTo(0);
    expect(o.y).toBeCloseTo(26);
    expect(o.z).toBeCloseTo(28);
  });

  it("keeps its distance as it turns", () => {
    const o = orbitOffset(1.3, MIN_PITCH, 10);
    expect(Math.hypot(o.x, o.y, o.z)).toBeCloseTo(10);
  });
});

describe("Orbit", () => {
  it("clamps the tilt at both ends", () => {
    const orbit = new Orbit();
    orbit.turn(0, 1e6);
    expect(orbit.pitch).toBe(MAX_PITCH);
    orbit.turn(0, -1e6);
    expect(orbit.pitch).toBe(MIN_PITCH);
  });

  it("turns freely and stays bounded", () => {
    const orbit = new Orbit();
    for (let i = 0; i < 100; i++) orbit.turn(500, 0);
    expect(Number.isFinite(orbit.yaw)).toBe(true);
    expect(Math.abs(orbit.yaw)).toBeLessThan(2 * Math.PI);
  });

  it("turns the view right when the mouse moves right", () => {
    const orbit = new Orbit();
    orbit.turn(Math.PI / 2 / 0.005, 0);
    const forward = toWorld({ x: 0, z: -1 }, orbit.yaw);
    expect(forward.x).toBeCloseTo(1);
    expect(forward.z).toBeCloseTo(0);
  });
});

describe("toWorld", () => {
  it("is unchanged before the camera turns", () => {
    expect(toWorld({ x: 0.6, z: -0.8 }, 0)).toEqual({ x: 0.6, z: -0.8 });
  });

  it("moves W away from the camera and D across it", () => {
    for (const yaw of [Math.PI / 2, 2, -2.5]) {
      const cam = orbitOffset(yaw, DEFAULT_PITCH, 1);
      const w = toWorld({ x: 0, z: -1 }, yaw);
      const d = toWorld({ x: 1, z: 0 }, yaw);
      // W points opposite the camera's horizontal offset.
      expect(w.x * cam.x + w.z * cam.z).toBeLessThan(0);
      expect(w.x * cam.z - w.z * cam.x).toBeCloseTo(0);
      expect(d.x * w.x + d.z * w.z).toBeCloseTo(0);
      // D stays on the same side of W as before turning (-Z × +X points down).
      expect(w.z * d.x - w.x * d.z).toBeLessThan(0);
    }
  });
});
