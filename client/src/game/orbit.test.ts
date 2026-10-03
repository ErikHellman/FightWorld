import { describe, expect, it } from "vitest";
import { TAVERN } from "../world/tavernFixture";
import {
  DEFAULT_PITCH,
  DISTANCE,
  GROUND_CLEARANCE,
  MAX_PITCH,
  MIN_PITCH,
  Orbit,
  TURN_SPEED,
  aboveGround,
  forward,
  nextAim,
  orbitOffset,
  roomFit,
  toWorld,
} from "./orbit";

describe("orbitOffset", () => {
  it("starts behind the player and a little above", () => {
    const o = orbitOffset(0, DEFAULT_PITCH, DISTANCE);
    const ahead = forward(0);
    expect(o.y).toBeGreaterThan(0);
    expect(o.y).toBeLessThan(Math.hypot(o.x, o.z));
    // The camera's horizontal offset points away from where the player looks.
    expect(o.x * ahead.x + o.z * ahead.z).toBeLessThan(0);
    expect(o.x * ahead.z - o.z * ahead.x).toBeCloseTo(0);
  });

  it("keeps its distance as it turns", () => {
    const o = orbitOffset(1.3, MIN_PITCH, 10);
    expect(Math.hypot(o.x, o.y, o.z)).toBeCloseTo(10);
  });

  it("can look up from below the target", () => {
    expect(MIN_PITCH).toBeLessThan(0);
    expect(orbitOffset(0, MIN_PITCH, 10).y).toBeLessThan(0);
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
    orbit.turn(Math.PI / 2 / TURN_SPEED, 0);
    const ahead = forward(orbit.yaw);
    expect(ahead.x).toBeCloseTo(1);
    expect(ahead.z).toBeCloseTo(0);
  });

  it("lowers the camera to look up when the mouse moves up", () => {
    const orbit = new Orbit();
    orbit.turn(0, -10);
    expect(orbit.pitch).toBeLessThan(DEFAULT_PITCH);
  });
});

describe("forward", () => {
  it("is where W moves", () => {
    for (const yaw of [0, 1, -2.5]) {
      const f = forward(yaw);
      const w = toWorld({ x: 0, z: -1 }, yaw);
      expect(f.x).toBeCloseTo(w.x);
      expect(f.z).toBeCloseTo(w.z);
      expect(Math.hypot(f.x, f.z)).toBeCloseTo(1);
    }
  });
});

describe("nextAim", () => {
  const prev = { x: 0.6, z: 0.8 };

  it("keeps the last aim while the player stands idle", () => {
    expect(nextAim(prev, 1.2, false)).toBe(prev);
  });

  it("follows the camera while the player moves or acts", () => {
    const aim = nextAim(prev, 1.2, true);
    const f = forward(1.2);
    expect(aim.x).toBeCloseTo(f.x);
    expect(aim.z).toBeCloseTo(f.z);
  });
});

describe("aboveGround", () => {
  it("lifts a camera that would sink into the terrain", () => {
    expect(aboveGround(1, 3)).toBe(3 + GROUND_CLEARANCE);
  });

  it("leaves a camera above the terrain alone", () => {
    expect(aboveGround(10, 3)).toBe(10);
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

describe("roomFit", () => {
  it("leaves the camera alone when it is inside the room", () => {
    expect(roomFit(TAVERN, 0, 1000, 3, 4, 0.8)).toBe(1);
  });

  it("pulls the camera in to stay inside the walls", () => {
    // From x = 5 the wall's reach is at 10 - 0.8 = 9.2: 4.2 of an 8 offset.
    expect(roomFit(TAVERN, 5, 1000, 8, 0, 0.8)).toBeCloseTo(4.2 / 8);
    expect(roomFit(TAVERN, 0, 1004, 0, 8, 0.8)).toBeCloseTo(3.2 / 8);
  });

  it("never pulls the camera all the way into the player", () => {
    expect(roomFit(TAVERN, 9.2, 1000, 8, 0, 0.8)).toBeGreaterThan(0);
  });
});
