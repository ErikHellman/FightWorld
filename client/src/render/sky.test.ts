import { describe, expect, it } from "vitest";
import type { DayLengths } from "../protocol/DayLengths";
import { skyAt } from "./sky";

const DAY: DayLengths = { dawn: 180, day: 720, dusk: 180, night: 360 };

describe("skyAt", () => {
  it("is bright by day and dark at night", () => {
    const noon = skyAt(180 + 360, DAY, 0);
    const midnight = skyAt(180 + 720 + 180 + 180, DAY, 0);
    expect(noon.night).toBe(0);
    expect(midnight.night).toBe(1);
    expect(noon.sun).toBeGreaterThan(midnight.sun * 3);
    expect(noon.ambient).toBeGreaterThan(midnight.ambient * 2);
    expect(noon.sky).toBe(0x9fd8f5);
  });

  it("blends through dawn and dusk without a jump", () => {
    let before = skyAt(0, DAY, 0);
    for (let s = 1; s <= 1440; s++) {
      const now = skyAt(s, DAY, 0);
      expect(Math.abs(now.sun - before.sun)).toBeLessThan(0.05);
      expect(Math.abs(now.night - before.night)).toBeLessThan(0.05);
      expect(Math.abs((now.sky >> 16) - (before.sky >> 16))).toBeLessThan(8);
      before = now;
    }
  });

  it("night ends where dawn begins", () => {
    expect(skyAt(1439.9, DAY, 0).night).toBeCloseTo(skyAt(0, DAY, 0).night, 1);
    expect(skyAt(90, DAY, 0).night).toBeLessThan(0.5);
    expect(skyAt(180 + 720 + 170, DAY, 0).night).toBeGreaterThan(0.5);
  });

  it("wraps any time into one day", () => {
    expect(skyAt(1440 + 500, DAY, 0)).toEqual(skyAt(500, DAY, 0));
    expect(skyAt(-940, DAY, 0)).toEqual(skyAt(500, DAY, 0));
  });

  it("rain dims and greys the day", () => {
    const dry = skyAt(500, DAY, 0);
    const wet = skyAt(500, DAY, 1);
    expect(wet.sun).toBeLessThan(dry.sun * 0.7);
    expect(wet.sky).not.toBe(dry.sky);
    expect(wet.night).toBe(dry.night);
    const half = skyAt(500, DAY, 0.5);
    expect(half.sun).toBeLessThan(dry.sun);
    expect(half.sun).toBeGreaterThan(wet.sun);
  });
});
