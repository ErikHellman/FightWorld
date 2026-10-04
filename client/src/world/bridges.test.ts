import { describe, expect, it } from "vitest";
import type { Bridge } from "../protocol/Bridge";
import { deckHeight, onBridge } from "./bridges";

// The same cases as crates/game/tests/bridges.rs.
const straight: Bridge = { model: 0, x: 10, z: -5, rot: 0, scale: 6, half_length: 6, half_width: 3, base: 2, rise: 1.5 };

describe("bridges", () => {
  it("a bridge is a rectangle along its heading", () => {
    expect(onBridge([straight], 10, -5)).toBe(true);
    expect(onBridge([straight], 12.9, 0.9)).toBe(true);
    expect(onBridge([straight], 13.1, -5)).toBe(false);
    expect(onBridge([straight], 10, 1.1)).toBe(false);
    const turned = [{ ...straight, rot: Math.PI / 2 }];
    expect(onBridge(turned, 15.9, -5)).toBe(true);
    expect(onBridge(turned, 10, -0.9)).toBe(false);
    expect(onBridge([], 10, -5)).toBe(false);
  });

  it("the deck arches from the banks", () => {
    expect(deckHeight([straight], 10, -5)).toBe(3.5);
    expect(deckHeight([straight], 10, 1)).toBeCloseTo(2);
    expect(deckHeight([straight], 11, -2)).toBeCloseTo(2 + 1.5 * 0.9375);
    expect(deckHeight([straight], 20, -5)).toBeNull();
  });
});
