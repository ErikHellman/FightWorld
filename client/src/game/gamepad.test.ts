import { describe, expect, it } from "vitest";
import { ButtonEdges, DEADZONE, PITCH_RATE, StickDir, YAW_RATE, deadzone, isPad, padFamily, stickTurn } from "./gamepad";
import { TURN_SPEED } from "./orbit";

describe("padFamily", () => {
  it("knows a DualSense in Chrome, Firefox and Safari", () => {
    expect(padFamily("DualSense Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)")).toBe("playstation");
    expect(padFamily("054c-0ce6-DualSense Wireless Controller")).toBe("playstation");
    expect(padFamily("DUALSHOCK 4 Wireless Controller")).toBe("playstation");
    expect(padFamily("Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 09cc)")).toBe("playstation");
  });

  it("knows an Xbox pad, though its name also says Wireless Controller", () => {
    expect(padFamily("Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)")).toBe("xbox");
    expect(padFamily("xinput")).toBe("xbox");
  });

  it("knows a Switch Pro controller", () => {
    expect(padFamily("Pro Controller (STANDARD GAMEPAD Vendor: 057e Product: 2009)")).toBe("nintendo");
  });

  it("calls anything else generic", () => {
    expect(padFamily("8BitDo Pro 2 (Vendor: 2dc8 Product: 6006)")).toBe("generic");
    expect(padFamily("")).toBe("generic");
  });
});

describe("deadzone", () => {
  it("rests inside the zone", () => {
    expect(deadzone(0.1, -0.1)).toEqual({ x: 0, z: 0 });
  });

  it("reaches full length at full tilt and never beyond", () => {
    const d = deadzone(1, 0);
    expect(Math.hypot(d.x, d.z)).toBeCloseTo(1);
    const corner = deadzone(1, 1);
    expect(Math.hypot(corner.x, corner.z)).toBeCloseTo(1);
  });

  it("starts from zero just past the edge and keeps the direction", () => {
    const d = deadzone(0, -(DEADZONE + 0.001));
    expect(Math.hypot(d.x, d.z)).toBeLessThan(0.01);
    expect(deadzone(0, -0.6).z).toBeLessThan(0);
    expect(deadzone(0, -0.6).x).toBe(0);
  });
});

describe("stickTurn", () => {
  it("turns at the full rate for full tilt, in mouse pixels", () => {
    const t = stickTurn(1, 0, 0.5);
    expect(t.dx * TURN_SPEED).toBeCloseTo(YAW_RATE * 0.5);
    expect(t.dy).toBeCloseTo(0);
    expect(stickTurn(0, -1, 1).dy * TURN_SPEED).toBeCloseTo(-PITCH_RATE);
  });

  it("turns gently for a small tilt", () => {
    expect(Math.abs(stickTurn(0.5, 0, 1).dx)).toBeLessThan(stickTurn(1, 0, 1).dx / 4);
    expect(stickTurn(0.1, 0.1, 1)).toEqual({ dx: 0, dy: 0 });
  });
});

describe("ButtonEdges", () => {
  it("does not fire for buttons already held at the first look", () => {
    const edges = new ButtonEdges();
    const first = edges.update([true, false]);
    expect(first.down.size).toBe(0);
    expect(edges.update([true, false]).down.size).toBe(0);
  });

  it("reports presses and releases once", () => {
    const edges = new ButtonEdges();
    edges.update([false, false]);
    expect([...edges.update([false, true]).down]).toEqual([1]);
    expect(edges.update([false, true]).down.size).toBe(0);
    expect([...edges.update([false, false]).up]).toEqual([1]);
  });

  it("primes again after a reset", () => {
    const edges = new ButtonEdges();
    edges.update([false]);
    edges.reset();
    expect(edges.update([true]).down.size).toBe(0);
  });
});

describe("StickDir", () => {
  it("fires once per push", () => {
    const dir = new StickDir();
    expect(dir.update(0, -0.9)).toBe("Up");
    expect(dir.update(0, -1)).toBeNull();
    expect(dir.update(0.4, 0)).toBeNull();
    expect(dir.update(0.1, 0)).toBeNull();
    expect(dir.update(0.8, 0.1)).toBe("Right");
  });

  it("ignores a small push", () => {
    expect(new StickDir().update(0.5, 0)).toBeNull();
  });
});

describe("isPad", () => {
  it("tells the pads from the keyboard and the touch screen", () => {
    expect(isPad("xbox")).toBe(true);
    expect(isPad("generic")).toBe(true);
    expect(isPad("keyboard")).toBe(false);
    expect(isPad("touch")).toBe(false);
  });
});
