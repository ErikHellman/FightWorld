import { describe, expect, it } from "vitest";
import type { Bridge } from "../protocol/Bridge";
import { deckHeight, keepOffSides, onBridge } from "./bridges";

// The same cases as crates/game/tests/bridges.rs.
/** A deck 10.8 long and 1.4 wide running along +Z through (10, -5). */
const straight: Bridge = {
  model: 0,
  x: 10,
  z: -5,
  rot: 0,
  model_rot: -Math.PI / 6,
  scale: 6,
  half_length: 5.4,
  half_width: 0.7,
  base: 2,
  rise: 1.2,
};

describe("bridges", () => {
  it("a bridge is a rectangle along its heading", () => {
    expect(onBridge([straight], 10, -5)).toBe(true);
    expect(onBridge([straight], 10.69, 0.3)).toBe(true);
    expect(onBridge([straight], 10.71, -5)).toBe(false);
    expect(onBridge([straight], 10, 0.41)).toBe(false);
    const turned = [{ ...straight, rot: Math.PI / 2 }];
    expect(onBridge(turned, 15.3, -5)).toBe(true);
    expect(onBridge(turned, 10, -5.71)).toBe(false);
    expect(onBridge([], 10, -5)).toBe(false);
  });

  it("the deck arches from the banks", () => {
    expect(deckHeight([straight], 10, -5)).toBe(3.2);
    expect(deckHeight([straight], 10, 0.4)).toBeCloseTo(2);
    expect(deckHeight([straight], 10.5, -2.3)).toBeCloseTo(2 + 1.2 * 0.9375);
    expect(deckHeight([straight], 20, -5)).toBeNull();
  });

  it("the sides of a deck are walls", () => {
    const b = [straight];
    const r = 0.5;
    const near = (p: { x: number; z: number }, x: number, z: number) => {
      expect(p.x).toBeCloseTo(x, 5);
      expect(p.z).toBeCloseTo(z, 5);
    };
    // From the middle of the deck, a step sideways ends at the kerb.
    near(keepOffSides(b, 10, -5, 11.5, -5, r), 10.7, -5);
    near(keepOffSides(b, 10, -5, 9, -4, r), 9.3, -4);
    // Along the deck, and off its end, the way is free.
    near(keepOffSides(b, 10, -5, 10, -3, r), 10, -3);
    near(keepOffSides(b, 10.5, -0.2, 10.9, 0.5, r), 10.9, 0.5);
    // Beside the bridge, nobody climbs over the kerb: the body stops against it.
    near(keepOffSides(b, 12, -5, 11, -5, r), 11.2, -5);
    near(keepOffSides(b, 8, -6, 9.4, -6, r), 8.8, -6);
    // The ends are open, in line with the deck.
    near(keepOffSides(b, 10, -11, 10, -10, r), 10, -10);
    near(keepOffSides(b, 10.6, 1, 10.6, 0.3, r), 10.6, 0.3);
    // Passing by the end, or far away, is nobody's business.
    near(keepOffSides(b, 12, -11, 12, -10, r), 12, -10);
    near(keepOffSides(b, 30, 30, 31, 31, r), 31, 31);
    near(keepOffSides([], 10, -5, 11.5, -5, r), 11.5, -5);
  });
});
