import { TURN_SPEED } from "./orbit";
import type { Vec2 } from "./prediction";

/** Whose button names a controller wears; the buttons themselves follow the standard mapping. */
export type PadFamily = "xbox" | "playstation" | "nintendo" | "generic";
/** What the player last played with, so hints can name the right buttons. */
export type Device = "keyboard" | "touch" | PadFamily;

/** Whether the device is a controller, which walks menus with a selection instead of a pointer. */
export function isPad(device: Device): device is PadFamily {
  return device !== "keyboard" && device !== "touch";
}

/** Button indices of the W3C "standard" gamepad mapping, named by position on an Xbox pad. */
export const BTN = {
  South: 0,
  East: 1,
  West: 2,
  North: 3,
  LeftBumper: 4,
  RightBumper: 5,
  LeftTrigger: 6,
  RightTrigger: 7,
  Select: 8,
  Start: 9,
  Up: 12,
  Down: 13,
  Left: 14,
  Right: 15,
} as const;

/** Everything a player can ask for by button; the menu ones only while a menu is open. */
export type Command =
  | "Attack"
  | "Skill1"
  | "Skill2"
  | "Skill3"
  | "Dodge"
  | "PickUp"
  | "Inventory"
  | "HealthPotion"
  | "ResourcePotion"
  | "WorldLog"
  | "Use"
  | "Drop"
  | "Close"
  | "Settings";

/** The pad button for each command. Start opens and closes the settings; the top button opens and closes the bags. */
export const PAD: Record<Command, number> = {
  Attack: BTN.RightTrigger,
  Skill1: BTN.LeftTrigger,
  Skill2: BTN.LeftBumper,
  Skill3: BTN.RightBumper,
  Dodge: BTN.South,
  PickUp: BTN.West,
  Inventory: BTN.North,
  HealthPotion: BTN.Left,
  ResourcePotion: BTN.Right,
  WorldLog: BTN.Down,
  Use: BTN.South,
  Drop: BTN.West,
  Close: BTN.East,
  Settings: BTN.Start,
};

/** A stick tilted less than this counts as resting. */
export const DEADZONE = 0.2;
/** Full right-stick tilt turns the camera this fast, in radians per second. */
export const YAW_RATE = 3;
export const PITCH_RATE = 1.8;

/** Tells the family from `Gamepad.id`, which carries the USB vendor id and usually a product name. */
export function padFamily(id: string): PadFamily {
  const s = id.toLowerCase();
  // Xbox first: "Xbox Wireless Controller" shares words with Sony's names.
  if (/045e|xbox|xinput/.test(s)) return "xbox";
  if (/054c|dualsense|dualshock|playstation/.test(s)) return "playstation";
  if (/057e|pro controller|joy-con|nintendo/.test(s)) return "nintendo";
  return "generic";
}

/** A round dead zone: rest inside it, and the rest of the throw rescaled to 0..1. */
export function deadzone(x: number, y: number, inner = DEADZONE): Vec2 {
  const len = Math.hypot(x, y);
  if (len <= inner) return { x: 0, z: 0 };
  const scaled = Math.min(1, (len - inner) / (1 - inner));
  return { x: (x / len) * scaled, z: (y / len) * scaled };
}

/**
 * The right stick as camera turning over `dt` seconds, in the mouse pixels `Orbit.turn` takes.
 * The response is squared so a small tilt aims finely. Stick up looks up, like the mouse.
 */
export function stickTurn(x: number, y: number, dt: number): { dx: number; dy: number } {
  const s = deadzone(x, y);
  const len = Math.hypot(s.x, s.z);
  return {
    dx: (s.x * len * YAW_RATE * dt) / TURN_SPEED,
    dy: (s.z * len * PITCH_RATE * dt) / TURN_SPEED,
  };
}

/** Which buttons went down or up since the last update. */
export class ButtonEdges {
  private last: boolean[] | null = null;

  /** The first update only learns what is held, so a button pressed before we looked does not fire. */
  update(pressed: boolean[]): { down: Set<number>; up: Set<number> } {
    const down = new Set<number>();
    const up = new Set<number>();
    if (this.last) {
      const n = Math.max(pressed.length, this.last.length);
      for (let i = 0; i < n; i++) {
        const now = pressed[i] ?? false;
        const was = this.last[i] ?? false;
        if (now && !was) down.add(i);
        else if (!now && was) up.add(i);
      }
    }
    this.last = pressed;
    return { down, up };
  }

  /** Forget everything, so the next update primes again. */
  reset(): void {
    this.last = null;
  }
}

export type Dir = "Up" | "Down" | "Left" | "Right";

/** Turns a stick into one direction at a time for menus: push past 0.6 to engage, below 0.3 to let go. */
export class StickDir {
  private held: Dir | null = null;

  /** The direction the stick newly points, or null if nothing changed. */
  update(x: number, y: number): Dir | null {
    const len = Math.hypot(x, y);
    if (this.held) {
      if (len >= 0.3) return null;
      this.held = null;
    }
    if (len < 0.6) return null;
    this.held = Math.abs(x) > Math.abs(y) ? (x > 0 ? "Right" : "Left") : y > 0 ? "Down" : "Up";
    return this.held;
  }
}

/** The D-pad buttons and the directions they point. */
export const DPAD: [number, Dir][] = [
  [BTN.Up, "Up"],
  [BTN.Down, "Down"],
  [BTN.Left, "Left"],
  [BTN.Right, "Right"],
];

/** Whether any button is down or a stick is pushed: the player is using this pad right now. */
export function padActive(pad: Gamepad): boolean {
  if (pad.buttons.some((b) => b.pressed)) return true;
  for (let i = 0; i + 1 < pad.axes.length && i < 4; i += 2) {
    if (Math.hypot(pad.axes[i]!, pad.axes[i + 1]!) > DEADZONE * 2) return true;
  }
  return false;
}

/** The connected pad used most recently, or null without one (or without the Gamepad API). */
export function readPad(): Gamepad | null {
  if (typeof navigator === "undefined" || !navigator.getGamepads) return null;
  let best: Gamepad | null = null;
  for (const pad of navigator.getGamepads()) {
    if (pad?.connected && (!best || pad.timestamp > best.timestamp)) best = pad;
  }
  return best;
}
