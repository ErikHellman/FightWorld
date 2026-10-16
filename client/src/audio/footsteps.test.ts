import { describe, expect, it } from "vitest";
import type { Bridge } from "../protocol/Bridge";
import { CRYPT } from "../world/cryptFixture";
import { TAVERN } from "../world/tavernFixture";
import { Footsteps, type SurfaceMap, stepSound, surfaceAt } from "./footsteps";

/** Binary-exact numbers, so frames add up without rounding. */
const DT = 0.125;
const INTERVAL = 0.5;

/** The frames (1-based) in which `id` puts a foot down over `n` frames. */
function frames(steps: Footsteps, id: number, n: number, moving = true): number[] {
  const downs: number[] = [];
  for (let i = 1; i <= n; i++) if (steps.step(id, moving, DT, INTERVAL)) downs.push(i);
  return downs;
}

describe("Footsteps", () => {
  it("puts the first foot down a quarter of a step after setting off, then one every step", () => {
    expect(frames(new Footsteps(), 1, 12)).toEqual([1, 5, 9]);
  });

  it("starts afresh after standing still", () => {
    const steps = new Footsteps();
    frames(steps, 1, 3);
    expect(frames(steps, 1, 2, false)).toEqual([]);
    expect(frames(steps, 1, 5)).toEqual([1, 5]);
  });

  it("puts down one foot, not a flurry, after a long frame", () => {
    const steps = new Footsteps();
    expect(steps.step(1, true, 5, INTERVAL)).toBe(true);
    expect(steps.step(1, true, DT, INTERVAL)).toBe(false);
  });

  it("keeps each fighter's pace apart", () => {
    const steps = new Footsteps();
    frames(steps, 1, 2);
    expect(frames(steps, 2, 1)).toEqual([1]);
  });
});

describe("surfaceAt", () => {
  // A bridge along X over a creek that runs along Z.
  const bridge: Bridge = { model: 0, x: 0, z: 20, rot: Math.PI / 2, model_rot: 1.047, scale: 1, half_length: 6, half_width: 2, base: 0, rise: 0.5 };
  const MAP: SurfaceMap = { tavern: TAVERN, crypt: CRYPT, bridges: [bridge], creeks: [[[0, -100], [0, 100]]], wade_half_width: 2 };

  it("hears boards in the tavern, stone on a bridge, water in a creek and grass elsewhere", () => {
    expect(surfaceAt(MAP, 0, 1000)).toBe("wood");
    expect(surfaceAt(MAP, 2200, 0)).toBe("wood");
    expect(surfaceAt(MAP, 1, 20)).toBe("stone");
    expect(surfaceAt(MAP, 1, 0)).toBe("water");
    expect(surfaceAt(MAP, 30, 0)).toBe("grass");
    expect(stepSound(MAP, 1, 0)).toBe("step.water");
  });
});
