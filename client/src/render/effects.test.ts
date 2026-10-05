import { describe, expect, it } from "vitest";
import { spinStep } from "./effects";

describe("spinStep", () => {
  it("turns a shot end over end by its turns per second", () => {
    expect(spinStep(3, 0.5)).toBeCloseTo(3 * Math.PI);
    expect(spinStep(0, 1)).toBe(0);
  });
});
