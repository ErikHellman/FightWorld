import type { Action } from "../protocol/Action";
import { ActionQueue } from "./actionQueue";
import {
  BTN,
  ButtonEdges,
  DPAD,
  type Device,
  type Dir,
  PAD,
  StickDir,
  deadzone,
  padActive,
  padFamily,
  readPad,
  stickTurn,
} from "./gamepad";
import { DEFAULT_KEYS, type KeyAction, type KeyBindings, MOVES, actionFor, copyKeys } from "./keymap";
import { MovementHold } from "./movementHold";
import { toWorld } from "./orbit";
import type { Vec2 } from "./prediction";
import { type StickView, type TouchButton, TouchSticks, touchOnly, touchPress } from "./touch";

/** Requests the game answers outside the input step. */
export type GameCommand =
  | "PickUp"
  | "Inventory"
  | "HealthPotion"
  | "ResourcePotion"
  | "Chat"
  | "Leaderboard"
  | "Minimap"
  | "WorldLog"
  | "Talents"
  | "Settings";
/** Pad presses while a menu is open. */
export type MenuCommand = Dir | "Use" | "Drop" | "Close";

/** The bound keys that queue a combat action rather than ask the game for something. */
const KEY_ACTIONS: Partial<Record<KeyAction, Action>> = { Skill1: "Skill1", Skill2: "Skill2", Skill3: "Skill3", Dodge: "Dodge" };
const KEY_COMMANDS: Partial<Record<KeyAction, GameCommand>> = {
  PickUp: "PickUp",
  Inventory: "Inventory",
  HealthPotion: "HealthPotion",
  ResourcePotion: "ResourcePotion",
  Chat: "Chat",
  Leaderboard: "Leaderboard",
  Minimap: "Minimap",
  WorldLog: "WorldLog",
  Settings: "Settings",
  Talents: "Talents",
};
/** Whether a modifier other than the key itself is held, as for a browser shortcut. */
function chorded(e: KeyboardEvent): boolean {
  return (
    (e.ctrlKey && !e.code.startsWith("Control")) || (e.metaKey && !e.code.startsWith("Meta")) || (e.altKey && !e.code.startsWith("Alt"))
  );
}
const PAD_ACTIONS: [number, Action][] = [
  [PAD.Skill1, "Skill1"],
  [PAD.Skill2, "Skill2"],
  [PAD.Skill3, "Skill3"],
  [PAD.Dodge, "Dodge"],
];
const PAD_COMMANDS: [number, GameCommand][] = [
  [PAD.PickUp, "PickUp"],
  [PAD.Inventory, "Inventory"],
  [PAD.Settings, "Settings"],
  [PAD.HealthPotion, "HealthPotion"],
  [PAD.ResourcePotion, "ResourcePotion"],
  [BTN.Select, "Leaderboard"],
  [PAD.WorldLog, "WorldLog"],
];
const NO_MOVE: Vec2 = { x: 0, z: 0 };
/** Browsers follow a tap with mouse events for old pages; those within this many milliseconds are not the mouse. */
const TOUCH_MOUSE_MS = 1000;

export class Input {
  private down = new Set<string>();
  private listeners = new AbortController();
  private actions = new ActionQueue();
  private movementHold = new MovementHold();
  /** The game has the mouse: it turns the camera and its buttons fight. */
  private held = false;
  /** The pointer lock is ours right now. */
  private locked = false;
  /** The last lock request answered with a promise, which reports refusals itself. */
  private promised = false;
  private turn = { dx: 0, dy: 0 };
  /** Whatever holds the attack down: the mouse button, the pad's trigger or the on-screen button. */
  private attackers = new Set<"mouse" | "pad" | "touch">();
  /** The left stick, past its dead zone, in screen space like the keys. */
  private padMove: Vec2 = NO_MOVE;
  private edges = new ButtonEdges();
  private stickDir = new StickDir();
  /** The fingers on the world: a stick on the left half, the camera on the right. */
  private sticks = new TouchSticks();
  /** When a finger last touched the screen, to tell the mouse events browsers make up after a tap. */
  private touchedAt = -Infinity;
  /** What the player last played with. */
  device: Device;
  private menuNow = false;
  /** While the player types in the chat, the keyboard is theirs, not the game's. */
  private typingNow = false;
  /** Which key does what, from the settings. */
  private bound: KeyBindings = copyKeys(DEFAULT_KEYS);
  /** Called once per press of a command's key (F, I, 1, 2, L and so on, as bound), or the pad or on-screen buttons for them. */
  onCommand: (command: GameCommand) => void = () => {};
  /** Called for each pad press while a menu is open. */
  onMenu: (command: MenuCommand) => void = () => {};
  /** Called when the player switches between keyboard and mouse, a touch screen and a pad, or between pads. */
  onDeviceChange: (device: Device) => void = () => {};
  /** Called when a click on the game takes the mouse back, before it is captured, or a tap on it leaves a menu or the chat. */
  onCaptureClick: () => void = () => {};

  constructor(private canvas: HTMLCanvasElement) {
    const pad = readPad();
    this.device = pad ? padFamily(pad.id) : touchOnly() ? "touch" : "keyboard";
    const signal = this.listeners.signal;
    window.addEventListener("keydown", (e) => this.typingNow || this.down.add(e.code), { signal });
    window.addEventListener("keyup", (e) => this.down.delete(e.code), { signal });
    window.addEventListener(
      "blur",
      () => {
        this.down.clear();
        this.forgetPad();
        this.forgetTouch();
        this.release();
      },
      { signal },
    );
    window.addEventListener(
      "keydown",
      (e) => {
        if (this.typingNow) return;
        const plain = !chorded(e);
        const bound = actionFor(this.bound, e.code);
        const command = bound ? KEY_COMMANDS[bound] : undefined;
        const action = bound ? KEY_ACTIONS[bound] : undefined;
        // Tab would otherwise walk the browser's focus away from the game, Space scroll it, and a
        // command's key type itself into the chat it opens; a held key repeats.
        if (plain && (command || action)) e.preventDefault();
        if (e.repeat) return;
        this.use("keyboard");
        if (plain && command) this.onCommand(command);
        // While locked the browser keeps Esc to itself and drops the lock instead.
        if (e.code === "Escape") this.release();
        else if (action) this.actions.press(action);
      },
      { signal },
    );
    window.addEventListener("gamepadconnected", (e) => this.use(padFamily(e.gamepad.id)), { signal });
    window.addEventListener(
      "gamepaddisconnected",
      () => {
        const left = readPad();
        this.forgetPad();
        this.use(left ? padFamily(left.id) : "keyboard");
      },
      { signal },
    );
    document.addEventListener(
      "pointerlockchange",
      () => {
        if (document.pointerLockElement === canvas) {
          this.locked = true;
          // A lock that lands after the mouse was let go is given straight back.
          if (!this.held) document.exitPointerLock();
        } else if (this.locked) {
          // Esc, or the browser, took the lock away.
          this.locked = false;
          this.release();
        }
      },
      { signal },
    );
    // Browsers whose request gives no promise only report a refusal here.
    document.addEventListener("pointerlockerror", () => this.promised || this.release(), { signal });
    window.addEventListener(
      "mousemove",
      (e) => {
        if (!this.held || this.fromTouch()) return;
        if (e.movementX !== 0 || e.movementY !== 0) this.use("keyboard");
        this.turn.dx += e.movementX;
        this.turn.dy += e.movementY;
      },
      { signal },
    );
    canvas.addEventListener(
      "mousedown",
      (e) => {
        if (this.fromTouch()) return;
        this.use("keyboard");
        if (!this.held) {
          // The click that takes the mouse back does not also attack.
          e.preventDefault();
          this.onCaptureClick();
          this.capture();
        } else if (e.button === 0) this.attack("mouse", true);
        else if (e.button === 2) this.actions.press("Skill1");
      },
      { signal },
    );
    window.addEventListener("mouseup", (e) => e.button === 0 && this.attack("mouse", false), { signal });
    canvas.addEventListener("contextmenu", (e) => e.preventDefault(), { signal });

    // Any finger anywhere, on the world or on a button, makes this a touch screen.
    window.addEventListener(
      "pointerdown",
      (e) => {
        if (e.pointerType !== "touch") return;
        this.touchedAt = performance.now();
        this.release();
        this.use("touch");
      },
      { capture: true, signal },
    );
    canvas.addEventListener(
      "pointerdown",
      (e) => {
        if (e.pointerType !== "touch") return;
        // No made-up mouse events, which would take the mouse and attack.
        e.preventDefault();
        // A tap on the world leaves the menus and the chat, as a click does.
        if (this.menuNow || this.typingNow) {
          this.onCaptureClick();
          return;
        }
        if (this.sticks.down(e.pointerId, { x: e.clientX, y: e.clientY }, canvas.clientWidth) === null) return;
        // The finger keeps steering when it slides over a button or off the canvas.
        try {
          canvas.setPointerCapture(e.pointerId);
        } catch {
          // Already gone; its pointerup still lets go.
        }
      },
      { signal },
    );
    const moved = (e: PointerEvent) => {
      if (e.pointerType !== "touch") return;
      this.touchedAt = performance.now();
      this.sticks.moved(e.pointerId, { x: e.clientX, y: e.clientY });
    };
    const lifted = (e: PointerEvent) => {
      if (e.pointerType !== "touch") return;
      this.touchedAt = performance.now();
      this.sticks.up(e.pointerId);
    };
    canvas.addEventListener("pointermove", moved, { signal });
    window.addEventListener("pointerup", lifted, { signal });
    window.addEventListener("pointercancel", lifted, { signal });
  }

  /** While a menu is open, the pad drives it instead of the character, and the fingers let go. */
  get menuOpen(): boolean {
    return this.menuNow;
  }

  set menuOpen(open: boolean) {
    this.menuNow = open;
    if (open) this.forgetTouch();
  }

  /** The on-screen stick to draw, or null while no thumb is on it. */
  get touchStick(): StickView | null {
    return this.sticks.stick;
  }

  /** An on-screen button goes down or comes up. Skills and the roll wait while a menu is open; the bags and potions do not. */
  touchButton(button: TouchButton, down: boolean): void {
    const press = touchPress(button);
    if (press.kind === "hold") this.attack("touch", down && !this.menuNow);
    else if (!down) return;
    else if (press.kind === "action") {
      if (!this.menuNow) this.actions.press(press.action);
    } else this.onCommand(press.command);
  }

  /** Use these key bindings from now on. */
  set keys(keys: KeyBindings) {
    this.bound = copyKeys(keys);
    // A key let go after it was moved would otherwise be held forever.
    this.down.clear();
  }

  /** Hand the keyboard to a text field, or take it back; held keys are let go. */
  set typing(on: boolean) {
    this.typingNow = on;
    if (on) this.down.clear();
  }

  /** Whether the game has the mouse. */
  get captured(): boolean {
    return this.held;
  }

  /** Take the mouse: hide and pin the cursor so its movement turns the camera. Needs a user gesture. */
  capture(): void {
    this.held = true;
    if (document.pointerLockElement === this.canvas) return;
    try {
      const request = this.canvas.requestPointerLock() as Promise<void> | undefined;
      this.promised = request instanceof Promise;
      request?.catch((e: unknown) => {
        // Where the page can never lock (an embedded view), turning still works from the
        // deltas while the cursor moves. Other refusals, such as asking again too soon
        // after Esc, leave the mouse free until the next click.
        const name = (e as { name?: unknown } | null)?.name;
        if (name !== "WrongDocumentError" && name !== "NotSupportedError") this.release();
      });
    } catch {
      // No pointer lock at all; the deltas still turn the camera.
    }
  }

  /** Give the mouse back to the page, for menus or leaving. */
  release(): void {
    this.held = false;
    this.attack("mouse", false);
    if (document.pointerLockElement === this.canvas) document.exitPointerLock();
  }

  /**
   * Read the pad once per frame: sticks move and turn, buttons queue actions and commands,
   * or, while a menu is open, drive the menu instead.
   */
  poll(frameDt: number): void {
    const pad = readPad();
    if (!pad) {
      this.forgetPad();
      return;
    }
    if (padActive(pad)) this.use(padFamily(pad.id));
    const { down, up } = this.edges.update(pad.buttons.map((b) => b.pressed));
    const [lx = 0, ly = 0, rx = 0, ry = 0] = pad.axes;
    // Track the stick every frame, so a stick already held as a menu opens does not move the selection.
    const stick = this.stickDir.update(lx, ly);

    if (this.menuOpen) {
      this.padMove = NO_MOVE;
      this.attack("pad", false);
      for (const [button, dir] of DPAD) if (down.has(button)) this.onMenu(dir);
      if (stick) this.onMenu(stick);
      if (down.has(PAD.Use)) this.onMenu("Use");
      if (down.has(PAD.Drop)) this.onMenu("Drop");
      if (down.has(PAD.Close) || down.has(PAD.Inventory) || down.has(PAD.Settings)) this.onMenu("Close");
      return;
    }

    this.padMove = deadzone(lx, ly);
    const t = stickTurn(rx, ry, frameDt);
    this.turn.dx += t.dx;
    this.turn.dy += t.dy;
    if (down.has(PAD.Attack)) this.attack("pad", true);
    else if (up.has(PAD.Attack)) this.attack("pad", false);
    for (const [button, action] of PAD_ACTIONS) if (down.has(button)) this.actions.press(action);
    for (const [button, command] of PAD_COMMANDS) if (down.has(button)) this.onCommand(command);
  }

  /** The action for this input step: a pressed skill or dodge, or the held attack. */
  takeAction(): Action {
    return this.actions.take();
  }

  /** Mouse movement in pixels, and the right stick's and the finger's turning as if they were, spent on the camera since the last call. */
  takeTurn(): { dx: number; dy: number } {
    const finger = this.sticks.takeTurn();
    const t = { dx: this.turn.dx + finger.dx, dy: this.turn.dy + finger.dy };
    this.turn = { dx: 0, dy: 0 };
    return t;
  }

  dispose(): void {
    this.forgetPad();
    this.forgetTouch();
    this.release();
    this.listeners.abort();
  }

  /** Send no movement until every movement key and the sticks have been let go, as after a door turns the camera. */
  holdMovementUntilReleased(): void {
    this.movementHold.hold();
  }

  /** Movement direction in world space; W, or the left stick or the thumb pushed up, moves away from a camera at `yaw`. */
  moveDir(yaw: number): Vec2 {
    let x = 0;
    let z = 0;
    let anyDown = false;
    for (const [move, d] of MOVES) {
      const code = this.bound[move];
      if (code !== null && this.down.has(code)) {
        anyDown = true;
        x += d.x;
        z += d.z;
      }
    }
    const padPushed = this.padMove.x !== 0 || this.padMove.z !== 0;
    const thumb = this.sticks.move;
    const thumbPushed = thumb.x !== 0 || thumb.z !== 0;
    if (!this.movementHold.allows(anyDown || padPushed || thumbPushed)) return { x: 0, z: 0 };
    const len = Math.hypot(x, z);
    if (len > 0) return toWorld({ x: x / len, z: z / len }, yaw);
    // The sticks keep their tilt, so a light push walks slower.
    if (padPushed) return toWorld(this.padMove, yaw);
    if (thumbPushed) return toWorld(thumb, yaw);
    return { x: 0, z: 0 };
  }

  private use(device: Device): void {
    if (device === this.device) return;
    this.device = device;
    this.onDeviceChange(device);
  }

  /** The mouse button, the pad trigger or the on-screen button holds the attack. */
  private attack(source: "mouse" | "pad" | "touch", held: boolean): void {
    const before = this.attackers.size > 0;
    if (held) this.attackers.add(source);
    else this.attackers.delete(source);
    const after = this.attackers.size > 0;
    if (after !== before || held) this.actions.holdAttack(after);
  }

  /** Whether a mouse event is one the browser made up after a tap. */
  private fromTouch(): boolean {
    return performance.now() - this.touchedAt < TOUCH_MOUSE_MS;
  }

  /** Let go of the stick, the camera drag and the on-screen attack. */
  private forgetTouch(): void {
    this.sticks.reset();
    this.attack("touch", false);
  }

  /** Let go of everything the pad holds; the next poll starts afresh, ignoring buttons already down. */
  private forgetPad(): void {
    this.padMove = NO_MOVE;
    this.attack("pad", false);
    this.edges.reset();
  }
}
