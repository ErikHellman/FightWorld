import { describe, expect, it } from "vitest";
import { Heightfield } from "./heightfield";

/** 3x3 grid, cell 2, origin -2, heights 0 except 4 in the middle, quantised over 0..4. */
function sample(): Heightfield {
  const heights = new Uint8Array(18);
  new DataView(heights.buffer).setUint16(4 * 2, 65535, true);
  return new Heightfield({ grid_size: 3, cell: 2, origin: -2, min_height: 0, max_height: 4, heights });
}

describe("Heightfield", () => {
  it("decodes little-endian u16 heights", () => {
    const hf = sample();
    expect(hf.at(1, 1)).toBeCloseTo(4);
    expect(hf.at(0, 0)).toBe(0);
  });

  it("interpolates between vertices", () => {
    const hf = sample();
    expect(hf.heightAt(0, 0)).toBeCloseTo(4);
    expect(hf.heightAt(1, 0)).toBeCloseTo(2);
    expect(hf.heightAt(1, 1)).toBeCloseTo(1);
  });

  it("clamps outside the grid", () => {
    const hf = sample();
    expect(hf.heightAt(100, -100)).toBe(0);
    expect(Number.isFinite(hf.heightAt(Infinity, -Infinity))).toBe(true);
    expect(Number.isFinite(hf.heightAt(NaN, 0))).toBe(true);
  });

  it("reads a view into a larger buffer", () => {
    const backing = new Uint8Array(30);
    const view = new Uint8Array(backing.buffer, 6, 18);
    new DataView(backing.buffer).setUint16(6 + 8, 65535, true);
    const hf = new Heightfield({ grid_size: 3, cell: 2, origin: -2, min_height: 0, max_height: 4, heights: view });
    expect(hf.at(1, 1)).toBeCloseTo(4);
  });
});
