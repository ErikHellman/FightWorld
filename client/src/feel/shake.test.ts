import { describe, expect, it } from "vitest";
import { MAX_SHAKE_OFFSET, Shake } from "./shake";

describe("Shake", () => {
  it("does nothing at rest", () => {
    expect(new Shake().update(0.016, 1)).toEqual({ x: 0, y: 0 });
  });

  it("caps trauma at 1 however many hits stack", () => {
    const s = new Shake();
    for (let i = 0; i < 10; i++) s.add(0.6);
    expect(s.trauma).toBe(1);
    const o = s.update(0, 0.37);
    expect(Math.abs(o.x)).toBeLessThanOrEqual(MAX_SHAKE_OFFSET);
    expect(Math.abs(o.y)).toBeLessThanOrEqual(MAX_SHAKE_OFFSET);
  });

  it("settles within a second", () => {
    const s = new Shake();
    s.add(1);
    for (let i = 0; i < 60; i++) s.update(1 / 60, i / 60);
    expect(s.trauma).toBe(0);
    expect(s.update(1 / 60, 1)).toEqual({ x: 0, y: 0 });
  });

  it("ignores negative or zero amounts", () => {
    const s = new Shake();
    s.add(-1);
    s.add(0);
    expect(s.trauma).toBe(0);
  });
});
