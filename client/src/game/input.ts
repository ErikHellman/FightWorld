import type { Action } from "../protocol/Action";
import { ActionQueue } from "./actionQueue";
import { MovementHold } from "./movementHold";
import { toWorld } from "./orbit";
import type { Vec2 } from "./prediction";

const KEYS: Record<string, Vec2> = {
  KeyW: { x: 0, z: -1 },
  KeyS: { x: 0, z: 1 },
  KeyA: { x: -1, z: 0 },
  KeyD: { x: 1, z: 0 },
};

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
  /** Called once per press of F, I, 1 or 2. */
  onKey: (code: string) => void = () => {};
  /** Called when a click on the game takes the mouse back, before it is captured. */
  onCaptureClick: () => void = () => {};

  constructor(private canvas: HTMLCanvasElement) {
    const signal = this.listeners.signal;
    window.addEventListener("keydown", (e) => this.down.add(e.code), { signal });
    window.addEventListener("keyup", (e) => this.down.delete(e.code), { signal });
    window.addEventListener(
      "blur",
      () => {
        this.down.clear();
        this.release();
      },
      { signal },
    );
    window.addEventListener(
      "keydown",
      (e) => {
        if (e.repeat) return;
        const plain = !e.ctrlKey && !e.metaKey && !e.altKey;
        if (plain && ["KeyF", "KeyI", "Digit1", "Digit2"].includes(e.code)) this.onKey(e.code);
        // While locked the browser keeps Esc to itself and drops the lock instead.
        if (e.code === "Escape") this.release();
        else if (e.code === "KeyQ") this.actions.press("Skill2");
        else if (e.code === "KeyE") this.actions.press("Skill3");
        else if (e.code === "Space") {
          e.preventDefault();
          this.actions.press("Dodge");
        }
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
        if (!this.held) return;
        this.turn.dx += e.movementX;
        this.turn.dy += e.movementY;
      },
      { signal },
    );
    canvas.addEventListener(
      "mousedown",
      (e) => {
        if (!this.held) {
          // The click that takes the mouse back does not also attack.
          e.preventDefault();
          this.onCaptureClick();
          this.capture();
        } else if (e.button === 0) this.actions.holdAttack(true);
        else if (e.button === 2) this.actions.press("Skill1");
      },
      { signal },
    );
    window.addEventListener("mouseup", (e) => e.button === 0 && this.actions.holdAttack(false), { signal });
    canvas.addEventListener("contextmenu", (e) => e.preventDefault(), { signal });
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
    this.actions.holdAttack(false);
    if (document.pointerLockElement === this.canvas) document.exitPointerLock();
  }

  /** The action for this input step: a pressed skill or dodge, or the held attack. */
  takeAction(): Action {
    return this.actions.take();
  }

  /** Mouse movement in pixels spent turning the camera since the last call. */
  takeTurn(): { dx: number; dy: number } {
    const t = this.turn;
    this.turn = { dx: 0, dy: 0 };
    return t;
  }

  dispose(): void {
    this.release();
    this.listeners.abort();
  }

  /** Send no movement until every movement key has been let go, as after a door turns the camera. */
  holdMovementUntilReleased(): void {
    this.movementHold.hold();
  }

  /** Movement direction in world space; W moves away from a camera at `yaw`. */
  moveDir(yaw: number): Vec2 {
    let x = 0;
    let z = 0;
    let anyDown = false;
    for (const [code, d] of Object.entries(KEYS)) {
      if (this.down.has(code)) {
        anyDown = true;
        x += d.x;
        z += d.z;
      }
    }
    if (!this.movementHold.allows(anyDown)) return { x: 0, z: 0 };
    const len = Math.hypot(x, z);
    return len > 0 ? toWorld({ x: x / len, z: z / len }, yaw) : { x: 0, z: 0 };
  }
}
