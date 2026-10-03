import { describe, expect, it } from "vitest";
import { distToCreeks, smoothstep } from "./math";

describe("smoothstep", () => {
  it("clamps and eases", () => {
    expect(smoothstep(1, 3, 0)).toBe(0);
    expect(smoothstep(1, 3, 9)).toBe(1);
    expect(smoothstep(1, 3, Infinity)).toBe(1);
    expect(smoothstep(1, 3, 2)).toBeCloseTo(0.5);
  });
});

describe("distToCreeks", () => {
  const creeks: [number, number][][] = [
    [
      [0, 0],
      [10, 0],
      [10, 10],
    ],
  ];

  it("is infinite without creeks", () => {
    expect(distToCreeks([], 1, 2)).toBe(Infinity);
  });

  it("measures to the nearest segment or end", () => {
    expect(distToCreeks(creeks, 5, 3)).toBeCloseTo(3);
    expect(distToCreeks(creeks, -4, 3)).toBeCloseTo(5);
    expect(distToCreeks(creeks, 12, 5)).toBeCloseTo(2);
  });
});
