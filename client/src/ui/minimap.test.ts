import { describe, expect, it } from "vitest";
import { nextMode, toMap } from "./minimap";

describe("toMap", () => {
  it("puts the world's centre in the middle and north at the top", () => {
    expect(toMap(0, 0, 260, 200)).toEqual({ x: 100, y: 100 });
    expect(toMap(-260, -260, 260, 200)).toEqual({ x: 0, y: 0 });
    expect(toMap(260, 130, 260, 200)).toEqual({ x: 200, y: 150 });
  });

  it("keeps what lies beyond the map on its edge", () => {
    expect(toMap(0, 1000, 260, 200)).toEqual({ x: 100, y: 200 });
    expect(toMap(-999, 0, 260, 200)).toEqual({ x: 0, y: 100 });
  });
});

describe("nextMode", () => {
  it("cycles small, large, hidden", () => {
    expect(nextMode("small")).toBe("large");
    expect(nextMode("large")).toBe("hidden");
    expect(nextMode("hidden")).toBe("small");
  });
});
