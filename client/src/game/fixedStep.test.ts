import { describe, expect, it } from "vitest";
import { consumeSteps } from "./fixedStep";

describe("consumeSteps", () => {
  it("returns whole steps and keeps the remainder", () => {
    const r = consumeSteps(0.12, 0.05, 5);
    expect(r.steps).toBe(2);
    expect(r.remainder).toBeCloseTo(0.02);
  });

  it("returns zero steps below one dt", () => {
    expect(consumeSteps(0.03, 0.05, 5)).toEqual({ steps: 0, remainder: 0.03 });
  });

  it("caps catch-up after a long pause and discards the backlog", () => {
    expect(consumeSteps(30, 0.05, 5)).toEqual({ steps: 5, remainder: 0 });
  });
});
