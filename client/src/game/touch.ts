import type { Action } from "../protocol/Action";
import { deadzone } from "./gamepad";
import type { GameCommand } from "./input";
import type { Vec2 } from "./prediction";

/** A spot on the screen, in CSS pixels. */
export interface Point {
  x: number;
  y: number;
}

/** How far the knob travels from the middle of the stick, in CSS pixels; a thumb dragged further pulls the stick along. */
export const STICK_RADIUS = 56;
/** A thumb this close to the middle, as a share of the radius, rests. */
export const STICK_DEADZONE = 0.15;
/** Camera turning per pixel a finger drags, as a share of what a pixel of mouse movement turns. */
export const LOOK_SCALE = 1.4;

/**
 * The stick where the thumb is now: its tilt in screen space (x right, z down, as the keys give it),
 * 0 at rest and 1 at the rim, and where the middle has to be so the thumb sits no further than the rim.
 */
export function stickAt(origin: Point, thumb: Point, radius = STICK_RADIUS): { move: Vec2; origin: Point } {
  const dx = thumb.x - origin.x;
  const dy = thumb.y - origin.y;
  const len = Math.hypot(dx, dy);
  // Past the rim the middle follows the thumb, so turning back answers at once.
  const pulled = len > radius ? { x: thumb.x - (dx / len) * radius, y: thumb.y - (dy / len) * radius } : origin;
  const k = Math.min(len, radius) / Math.max(len, 1e-9) / radius;
  return { move: deadzone(dx * k, dy * k, STICK_DEADZONE), origin: pulled };
}

/** What a finger on the world does: the left half of the screen moves, the right half looks. */
export type FingerRole = "move" | "look";

/** The virtual stick to draw: its middle and the thumb on it, which the rim holds in. */
export interface StickView {
  origin: Point;
  knob: Point;
}

/**
 * The fingers on the world. The first finger to land on the left half becomes the stick, which
 * appears where it lands; the first on the right half drags the camera like the mouse. Any more
 * fingers on a side already taken are ignored, so a stray palm does nothing.
 */
export class TouchSticks {
  private moveId: number | null = null;
  private origin: Point = { x: 0, y: 0 };
  private thumb: Point = { x: 0, y: 0 };
  private moveVec: Vec2 = { x: 0, z: 0 };
  private lookId: number | null = null;
  private lookAt: Point = { x: 0, y: 0 };
  private turn = { dx: 0, dy: 0 };

  /** A finger lands at `p` on a world `width` wide; returns what it does, or null when its side is taken. */
  down(id: number, p: Point, width: number): FingerRole | null {
    if (p.x < width / 2) {
      if (this.moveId !== null) return null;
      this.moveId = id;
      this.origin = { ...p };
      this.thumb = { ...p };
      this.moveVec = { x: 0, z: 0 };
      return "move";
    }
    if (this.lookId !== null) return null;
    this.lookId = id;
    this.lookAt = { ...p };
    return "look";
  }

  /** A finger moves to `p`. */
  moved(id: number, p: Point): void {
    if (id === this.moveId) {
      const s = stickAt(this.origin, p);
      this.origin = s.origin;
      this.thumb = { ...p };
      this.moveVec = s.move;
    } else if (id === this.lookId) {
      this.turn.dx += (p.x - this.lookAt.x) * LOOK_SCALE;
      this.turn.dy += (p.y - this.lookAt.y) * LOOK_SCALE;
      this.lookAt = { ...p };
    }
  }

  /** A finger lifts, or the browser takes it away. */
  up(id: number): void {
    if (id === this.moveId) {
      this.moveId = null;
      this.moveVec = { x: 0, z: 0 };
    } else if (id === this.lookId) this.lookId = null;
  }

  /** Let go of every finger, as when a menu opens or the page loses focus. */
  reset(): void {
    this.moveId = null;
    this.lookId = null;
    this.moveVec = { x: 0, z: 0 };
    this.turn = { dx: 0, dy: 0 };
  }

  /** The stick's tilt in screen space, like the pad's left stick. */
  get move(): Vec2 {
    return this.moveVec;
  }

  /** The stick to draw, or null while no thumb is on it. The middle is pulled along, so the thumb never leaves the rim. */
  get stick(): StickView | null {
    if (this.moveId === null) return null;
    return { origin: { ...this.origin }, knob: { ...this.thumb } };
  }

  /** The drag spent on the camera since the last call, in the mouse pixels `Orbit.turn` takes. */
  takeTurn(): { dx: number; dy: number } {
    const t = this.turn;
    this.turn = { dx: 0, dy: 0 };
    return t;
  }
}

/** The on-screen buttons the game hears; the ☰ button opens a sheet of its own. */
export type TouchButton =
  | "Attack"
  | "Skill1"
  | "Skill2"
  | "Skill3"
  | "Dodge"
  | "PickUp"
  | "Inventory"
  | "HealthPotion"
  | "ResourcePotion";

/** What a button does: hold the attack while pressed, queue an action, or ask the game for something once. */
export type TouchPress = { kind: "hold" } | { kind: "action"; action: Action } | { kind: "command"; command: GameCommand };

const TOUCH_PRESSES: Record<TouchButton, TouchPress> = {
  Attack: { kind: "hold" },
  Skill1: { kind: "action", action: "Skill1" },
  Skill2: { kind: "action", action: "Skill2" },
  Skill3: { kind: "action", action: "Skill3" },
  Dodge: { kind: "action", action: "Dodge" },
  PickUp: { kind: "command", command: "PickUp" },
  Inventory: { kind: "command", command: "Inventory" },
  HealthPotion: { kind: "command", command: "HealthPotion" },
  ResourcePotion: { kind: "command", command: "ResourcePotion" },
};

/** Whether `name` (a button's `data-touch`) is one of the game's buttons. */
export function isTouchButton(name: string | undefined): name is TouchButton {
  return name !== undefined && Object.hasOwn(TOUCH_PRESSES, name);
}

/** What pressing `button` does. */
export function touchPress(button: TouchButton): TouchPress {
  return TOUCH_PRESSES[button];
}

/** The ☰ sheet: what has no button of its own on a touch screen, in the order listed. */
export const TOUCH_MENU: [GameCommand, string][] = [
  ["Settings", "Settings"],
  ["Chat", "Chat"],
  ["Talents", "Talents"],
  ["Leaderboard", "Leaderboard"],
  ["Minimap", "Minimap"],
  ["WorldLog", "World log"],
];

/** Whether the screen is touch only (a phone or a tablet without a mouse), for the first guess before any input. */
export function touchOnly(): boolean {
  return typeof matchMedia === "function" && matchMedia("(hover: none) and (pointer: coarse)").matches;
}
