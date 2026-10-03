import { describe, expect, it } from "vitest";
import { DayClock } from "./dayClock";

describe("DayClock", () => {
  it("runs on from what the server last said", () => {
    const clock = new DayClock(1440);
    clock.sync(100, 5_000);
    expect(clock.at(5_000)).toBe(100);
    expect(clock.at(7_500)).toBeCloseTo(102.5);
  });

  it("wraps past the end of the day", () => {
    const clock = new DayClock(1440);
    clock.sync(1435, 0);
    expect(clock.at(10_000)).toBeCloseTo(5);
  });

  it("takes the server's word over its own", () => {
    const clock = new DayClock(1440);
    clock.sync(100, 0);
    clock.sync(300, 1_000);
    expect(clock.at(2_000)).toBeCloseTo(301);
  });
});
