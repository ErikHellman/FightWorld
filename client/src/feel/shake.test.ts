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

  describe("addBatch", () => {
    it("counts two equal batches within the window as one", () => {
      const s = new Shake();
      s.addBatch(0.6, 10, 0.15);
      s.addBatch(0.6, 10.1, 0.15);
      expect(s.trauma).toBeCloseTo(0.6);
    });

    it("adds only the excess of a stronger later batch", () => {
      const s = new Shake();
      s.addBatch(0.35, 10, 0.15);
      s.addBatch(0.6, 10.1, 0.15);
      expect(s.trauma).toBeCloseTo(0.6);
    });

    it("adds nothing for a weaker later batch", () => {
      const s = new Shake();
      s.addBatch(0.6, 10, 0.15);
      s.addBatch(0.35, 10.1, 0.15);
      expect(s.trauma).toBeCloseTo(0.6);
    });

    it("stacks batches that are further apart than the window", () => {
      const s = new Shake();
      s.addBatch(0.6, 10, 0.15);
      s.addBatch(0.6, 10.2, 0.15);
      expect(s.trauma).toBe(1);
    });

    it("does not open a window for a zero batch", () => {
      const s = new Shake();
      s.addBatch(0, 10, 0.15);
      s.addBatch(0.6, 10.1, 0.15);
      expect(s.trauma).toBeCloseTo(0.6);
      s.addBatch(-1, 10.2, 0.15);
      expect(s.trauma).toBeCloseTo(0.6);
    });
  });
});
