import * as THREE from "three";
import type { Action } from "../protocol/Action";
import { ActionQueue } from "./actionQueue";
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

  constructor(canvas: HTMLCanvasElement) {
    const signal = this.listeners.signal;
    window.addEventListener("keydown", (e) => this.down.add(e.code), { signal });
    window.addEventListener("keyup", (e) => this.down.delete(e.code), { signal });
    window.addEventListener(
      "blur",
      () => {
        this.down.clear();
        this.actions.holdAttack(false);
      },
      { signal },
    );
    window.addEventListener(
      "keydown",
      (e) => {
        if (e.repeat) return;
        if (e.code === "KeyQ") this.actions.press("Skill2");
        else if (e.code === "KeyE") this.actions.press("Skill3");
        else if (e.code === "Space") {
          e.preventDefault();
          this.actions.press("Dodge");
        }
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

  dispose(): void {
    this.listeners.abort();
  }

  /** Movement direction in world space; the camera looks along -Z so W is -Z. */
  moveDir(): Vec2 {
    let x = 0;
    let z = 0;
    for (const [code, d] of Object.entries(KEYS)) {
      if (this.down.has(code)) {
        x += d.x;
        z += d.z;
      }
    }
    const len = Math.hypot(x, z);
    return len > 0 ? { x: x / len, z: z / len } : { x: 0, z: 0 };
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
