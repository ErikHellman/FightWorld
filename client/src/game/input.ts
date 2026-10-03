import * as THREE from "three";
import type { Action } from "../protocol/Action";
import { ActionQueue } from "./actionQueue";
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
  private mouse = new THREE.Vector2(0, 0);
  private raycaster = new THREE.Raycaster();
  private ground = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);

  private listeners = new AbortController();
  private actions = new ActionQueue();
  /** Shift is held: mouse movement turns the camera and the aim stays where it was. */
  private turning = false;
  private turn = { dx: 0, dy: 0 };
  /** Called once per press of F, I, 1 or 2. */
  onKey: (code: string) => void = () => {};

  constructor(private canvas: HTMLCanvasElement) {
    const signal = this.listeners.signal;
    window.addEventListener("keydown", (e) => this.down.add(e.code), { signal });
    window.addEventListener("keyup", (e) => this.down.delete(e.code), { signal });
    window.addEventListener(
      "blur",
      () => {
        this.down.clear();
        this.actions.holdAttack(false);
        this.stopTurning();
      },
      { signal },
    );
    window.addEventListener(
      "keydown",
      (e) => {
        if (e.repeat) return;
        const plain = !e.ctrlKey && !e.metaKey && !e.altKey;
        if (plain && ["KeyF", "KeyI", "Digit1", "Digit2"].includes(e.code)) this.onKey(e.code);
        if (e.code === "ShiftLeft" || e.code === "ShiftRight") this.startTurning();
        else if (e.code === "KeyQ") this.actions.press("Skill2");
        else if (e.code === "KeyE") this.actions.press("Skill3");
        else if (e.code === "Space") {
          e.preventDefault();
          this.actions.press("Dodge");
        }
      },
      { signal },
    );
    window.addEventListener(
      "keyup",
      (e) => {
        if (e.code !== "ShiftLeft" && e.code !== "ShiftRight") return;
        // The other Shift key keeps turning.
        if (!this.down.has("ShiftLeft") && !this.down.has("ShiftRight")) this.stopTurning();
      },
      { signal },
    );
    // Esc or the browser can drop the lock at any time; a lock that lands after Shift
    // was released is given straight back.
    document.addEventListener(
      "pointerlockchange",
      () => {
        if (document.pointerLockElement === canvas) {
          if (!this.turning) document.exitPointerLock();
        } else {
          this.turning = false;
        }
      },
      { signal },
    );
    // Locked or not, the raw deltas turn the camera; without the lock the cursor can
    // wander off the canvas, so listen on the window.
    window.addEventListener(
      "mousemove",
      (e) => {
        if (!this.turning) return;
        this.turn.dx += e.movementX;
        this.turn.dy += e.movementY;
      },
      { signal },
    );
    canvas.addEventListener(
      "mousedown",
      (e) => {
        if (e.button === 0) this.actions.holdAttack(true);
        else if (e.button === 2) this.actions.press("Skill1");
      },
      { signal },
    );
    window.addEventListener("mouseup", (e) => e.button === 0 && this.actions.holdAttack(false), { signal });
    canvas.addEventListener("contextmenu", (e) => e.preventDefault(), { signal });
    canvas.addEventListener(
      "mousemove",
      (e) => {
        if (this.turning) return;
        const r = canvas.getBoundingClientRect();
        this.mouse.set(((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1);
      },
      { signal },
    );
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
    this.stopTurning();
    this.listeners.abort();
  }

  private startTurning(): void {
    this.turning = true;
    // Hiding and pinning the cursor keeps the aim under it while the world turns.
    // Without the lock, turning still works from the deltas.
    try {
      Promise.resolve(this.canvas.requestPointerLock()).catch(() => {});
    } catch {
      // Not supported here.
    }
  }

  private stopTurning(): void {
    this.turning = false;
    if (document.pointerLockElement === this.canvas) document.exitPointerLock();
  }

  /** Movement direction in world space; W moves up the screen for a camera at `yaw`. */
  moveDir(yaw: number): Vec2 {
    let x = 0;
    let z = 0;
    for (const [code, d] of Object.entries(KEYS)) {
      if (this.down.has(code)) {
        x += d.x;
        z += d.z;
      }
    }
    const len = Math.hypot(x, z);
    return len > 0 ? toWorld({ x: x / len, z: z / len }, yaw) : { x: 0, z: 0 };
  }

  /** Direction from `from` to the point under the cursor on a horizontal plane at height `y`. */
  aimDir(camera: THREE.Camera, from: Vec2, y: number): Vec2 {
    this.raycaster.setFromCamera(this.mouse, camera);
    this.ground.constant = -y;
    const hit = new THREE.Vector3();
    if (!this.raycaster.ray.intersectPlane(this.ground, hit)) return { x: 0, z: 1 };
    return { x: hit.x - from.x, z: hit.z - from.z };
  }
}
