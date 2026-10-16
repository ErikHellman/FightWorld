import { describe, expect, it } from "vitest";
import { LOOK_SCALE, STICK_RADIUS, TOUCH_MENU, TouchSticks, isTouchButton, stickAt, touchPress } from "./touch";

const WIDTH = 800;

describe("stickAt", () => {
  it("rests near the middle", () => {
    const s = stickAt({ x: 100, y: 100 }, { x: 103, y: 102 });
    expect(s.move).toEqual({ x: 0, z: 0 });
    expect(s.origin).toEqual({ x: 100, y: 100 });
  });

  it("tilts fully at the rim, down the screen as +z like the S key", () => {
    const s = stickAt({ x: 100, y: 100 }, { x: 100, y: 100 + STICK_RADIUS });
    expect(s.move.x).toBeCloseTo(0);
    expect(s.move.z).toBeCloseTo(1);
  });

  it("walks slower on a light push", () => {
    const s = stickAt({ x: 0, y: 0 }, { x: STICK_RADIUS / 2, y: 0 });
    expect(s.move.x).toBeGreaterThan(0.3);
    expect(s.move.x).toBeLessThan(0.6);
    expect(s.move.z).toBeCloseTo(0);
  });

  it("pulls the middle along past the rim", () => {
    const s = stickAt({ x: 0, y: 0 }, { x: STICK_RADIUS * 3, y: 0 });
    expect(s.move.x).toBeCloseTo(1);
    expect(s.origin.x).toBeCloseTo(STICK_RADIUS * 2);
    expect(s.origin.y).toBeCloseTo(0);
  });
});

describe("TouchSticks", () => {
  it("makes the left half a stick that appears where the thumb lands", () => {
    const t = new TouchSticks();
    expect(t.stick).toBeNull();
    expect(t.down(1, { x: 120, y: 300 }, WIDTH)).toBe("move");
    expect(t.stick).toEqual({ origin: { x: 120, y: 300 }, knob: { x: 120, y: 300 } });
    t.moved(1, { x: 120, y: 300 - STICK_RADIUS });
    expect(t.move.z).toBeCloseTo(-1);
    t.up(1);
    expect(t.move).toEqual({ x: 0, z: 0 });
    expect(t.stick).toBeNull();
  });

  it("keeps the knob on the rim when the thumb runs off", () => {
    const t = new TouchSticks();
    t.down(1, { x: 100, y: 100 }, WIDTH);
    t.moved(1, { x: 100 + STICK_RADIUS * 2, y: 100 });
    const s = t.stick!;
    expect(s.knob.x - s.origin.x).toBeCloseTo(STICK_RADIUS);
    // Coming back a little turns the stick at once.
    t.moved(1, { x: 100 + STICK_RADIUS * 2, y: 100 + STICK_RADIUS });
    expect(t.move.z).toBeGreaterThan(0.5);
  });

  it("turns the camera by the drag on the right half, like the mouse", () => {
    const t = new TouchSticks();
    expect(t.down(2, { x: 600, y: 200 }, WIDTH)).toBe("look");
    t.moved(2, { x: 610, y: 195 });
    t.moved(2, { x: 630, y: 195 });
    expect(t.takeTurn()).toEqual({ dx: 30 * LOOK_SCALE, dy: -5 * LOOK_SCALE });
    expect(t.takeTurn()).toEqual({ dx: 0, dy: 0 });
    expect(t.move).toEqual({ x: 0, z: 0 });
  });

  it("moves and looks with two fingers at once, ignoring a third on a taken side", () => {
    const t = new TouchSticks();
    expect(t.down(1, { x: 100, y: 300 }, WIDTH)).toBe("move");
    expect(t.down(2, { x: 600, y: 300 }, WIDTH)).toBe("look");
    expect(t.down(3, { x: 200, y: 200 }, WIDTH)).toBeNull();
    t.moved(3, { x: 400, y: 200 });
    expect(t.move).toEqual({ x: 0, z: 0 });
    t.moved(1, { x: 100 + STICK_RADIUS, y: 300 });
    t.moved(2, { x: 590, y: 300 });
    expect(t.move.x).toBeCloseTo(1);
    expect(t.takeTurn().dx).toBeCloseTo(-10 * LOOK_SCALE);
    // Lifting the look finger leaves the stick alone, and frees the side for the next finger.
    t.up(2);
    expect(t.move.x).toBeCloseTo(1);
    expect(t.down(4, { x: 700, y: 100 }, WIDTH)).toBe("look");
  });

  it("lets go of everything on reset", () => {
    const t = new TouchSticks();
    t.down(1, { x: 100, y: 300 }, WIDTH);
    t.moved(1, { x: 100, y: 400 });
    t.down(2, { x: 600, y: 300 }, WIDTH);
    t.moved(2, { x: 650, y: 300 });
    t.reset();
    expect(t.move).toEqual({ x: 0, z: 0 });
    expect(t.stick).toBeNull();
    expect(t.takeTurn()).toEqual({ dx: 0, dy: 0 });
    expect(t.down(5, { x: 50, y: 50 }, WIDTH)).toBe("move");
  });
});

describe("touch buttons", () => {
  it("holds the attack and queues skills and the roll", () => {
    expect(touchPress("Attack")).toEqual({ kind: "hold" });
    expect(touchPress("Skill2")).toEqual({ kind: "action", action: "Skill2" });
    expect(touchPress("Dodge")).toEqual({ kind: "action", action: "Dodge" });
  });

  it("asks the game for picking up, the bags and the potions", () => {
    expect(touchPress("PickUp")).toEqual({ kind: "command", command: "PickUp" });
    expect(touchPress("Inventory")).toEqual({ kind: "command", command: "Inventory" });
    expect(touchPress("HealthPotion")).toEqual({ kind: "command", command: "HealthPotion" });
    expect(touchPress("ResourcePotion")).toEqual({ kind: "command", command: "ResourcePotion" });
  });

  it("knows its own buttons by name only", () => {
    expect(isTouchButton("Skill1")).toBe(true);
    expect(isTouchButton("Settings")).toBe(false);
    expect(isTouchButton("toString")).toBe(false);
    expect(isTouchButton(undefined)).toBe(false);
  });

  it("puts settings and chat on the ☰ sheet", () => {
    const commands = TOUCH_MENU.map(([c]) => c);
    expect(commands).toContain("Settings");
    expect(commands).toContain("Chat");
    expect(new Set(commands).size).toBe(commands.length);
  });
});
