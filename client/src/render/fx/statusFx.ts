import * as THREE from "three";
import { type Attachment, STATUS_CUES, type StatusName, statusChanges, statusGlow, statusOpacity, statusesOf } from "../../feel/statuses";
import { FLAG } from "../../ui/status";
import type { EntityView } from "../entityView";
import type { FxOutput } from "./kit";
import { fxTexture } from "./textures";

/** What a body wears for its statuses, and how far along its emissions are. */
interface Worn {
  view: EntityView;
  flags: number;
  parts: Map<StatusName, THREE.Object3D>;
  /** Particles owed but not yet given off, per status. */
  emitted: Map<StatusName, number>;
}

/** Particles a status may owe at once, so a long pause (a hidden tab) does not flood the pools. */
const MAX_OWED = 3;

/** Seconds vines take to grow round the feet. */
const VINE_GROW = 0.25;

let vineGeometry: THREE.TorusGeometry | null = null;
let shieldGeometry: THREE.CylinderGeometry | null = null;

function sprite(texture: "star" | "spark", color: number, size: number): THREE.Sprite {
  const material = new THREE.SpriteMaterial({
    map: fxTexture(texture),
    color,
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
  });
  const s = new THREE.Sprite(material);
  s.scale.setScalar(size);
  return s;
}

/** What a body `height` tall, facing +Z, wears for `kind`. */
export function makePart(kind: Attachment, height: number): THREE.Group {
  const group = new THREE.Group();
  switch (kind) {
    case "stars":
      group.position.y = height + 0.25;
      for (let i = 0; i < 3; i++) {
        const star = sprite("star", 0xffe066, 0.3);
        const a = (i * Math.PI * 2) / 3;
        star.position.set(Math.sin(a) * 0.35, 0, Math.cos(a) * 0.35);
        group.add(star);
      }
      break;
    case "sparks":
      group.position.y = height + 0.1;
      for (let i = 0; i < 4; i++) {
        const spark = sprite("spark", 0xd8ecff, 0.28);
        const a = (i * Math.PI) / 2 + 0.4;
        spark.position.set(Math.sin(a) * 0.4, (i % 2) * 0.15, Math.cos(a) * 0.4);
        group.add(spark);
      }
      break;
    case "vines":
      vineGeometry ??= new THREE.TorusGeometry(0.45, 0.04, 6, 24, Math.PI * 0.7);
      group.position.y = 0.05;
      group.scale.setScalar(0.01);
      for (let i = 0; i < 5; i++) {
        const pivot = new THREE.Group();
        pivot.rotation.y = (i * Math.PI * 2) / 5;
        const vine = new THREE.Mesh(vineGeometry, new THREE.MeshLambertMaterial({ color: i % 2 ? 0x4f7a2a : 0x3d6b22 }));
        // Nearly flat on the ground, curling up at alternate tilts.
        vine.rotation.x = Math.PI / 2 + (i % 2 ? 0.35 : -0.35);
        pivot.add(vine);
        group.add(pivot);
      }
      break;
    case "shield": {
      // The front 120°, as BLOCK_FRONT_HALF_ANGLE in crates/game/src/combat/defs.rs.
      shieldGeometry ??= new THREE.CylinderGeometry(0.95, 0.95, 1.9, 24, 1, true, -Math.PI / 3, (Math.PI * 2) / 3);
      const material = new THREE.MeshBasicMaterial({
        color: 0x9fd4ff,
        transparent: true,
        opacity: 0.28,
        depthWrite: false,
        blending: THREE.AdditiveBlending,
        side: THREE.DoubleSide,
      });
      const shield = new THREE.Mesh(shieldGeometry, material);
      shield.position.y = 0.95;
      group.add(shield);
      break;
    }
  }
  return group;
}

function animatePart(kind: Attachment, part: THREE.Object3D, time: number, dt: number): void {
  switch (kind) {
    case "stars":
      part.rotation.y += 3 * dt;
      break;
    case "sparks":
      part.children.forEach((child, i) => {
        (child as THREE.Sprite).material.opacity = 0.5 + 0.5 * Math.sin(time * 20 + i * 1.7);
      });
      break;
    case "vines":
      part.scale.setScalar(Math.min(1, part.scale.x + dt / VINE_GROW));
      break;
    case "shield":
      ((part.children[0] as THREE.Mesh).material as THREE.MeshBasicMaterial).opacity = 0.25 + 0.05 * Math.sin(time * 6);
      break;
  }
}

/** Takes a part off and frees the materials it made; the geometries are shared. */
function disposePart(part: THREE.Object3D): void {
  part.removeFromParent();
  part.traverse((node) => {
    ((node as Partial<THREE.Mesh>).material as THREE.Material | undefined)?.dispose();
  });
}

/** What statuses look like on a body: what it wears, a glow, a sway, see-through, and what it gives off. */
export class StatusFx {
  private out: Pick<FxOutput, "play">;
  private worn = new Map<number, Worn>();

  constructor(out: Pick<FxOutput, "play">) {
    this.out = out;
  }

  /** Dresses `id`'s body for `flags`. Call once a frame per fighter, after its view is placed; `time` in seconds. */
  update(id: number, view: EntityView, flags: number, dt: number, time: number): void {
    // The dead show none of it.
    const live = (flags & FLAG.dead) !== 0 ? 0 : flags;
    let worn = this.worn.get(id);
    if (!worn) {
      worn = { view, flags: 0, parts: new Map(), emitted: new Map() };
      this.worn.set(id, worn);
    }
    if (worn.view !== view) {
      // A view rebuilt for new gear keeps what the old one wore.
      for (const part of worn.parts.values()) view.object.add(part);
      worn.view = view;
    }
    const { on, off } = statusChanges(worn.flags, live);
    worn.flags = live;
    for (const name of off) {
      const part = worn.parts.get(name);
      if (part) disposePart(part);
      worn.parts.delete(name);
      worn.emitted.delete(name);
    }
    for (const name of on) {
      const kind = STATUS_CUES[name].attach;
      if (!kind) continue;
      const part = makePart(kind, view.height);
      view.object.add(part);
      worn.parts.set(name, part);
    }
    for (const [name, part] of worn.parts) animatePart(STATUS_CUES[name].attach!, part, time, dt);
    view.glow(statusGlow(live, time));
    view.wobble((live & FLAG.staggered) !== 0);
    view.setOpacity(statusOpacity(live));
    // Someone this client cannot see (hidden, or out of view) gives off nothing where they were last seen.
    if (!view.object.visible) {
      worn.emitted.clear();
      return;
    }
    const at = { x: view.object.position.x, z: view.object.position.z, facing: 0 };
    for (const name of statusesOf(live)) {
      const emit = STATUS_CUES[name].emit;
      if (!emit) continue;
      let due = Math.min(MAX_OWED, (worn.emitted.get(name) ?? 0) + emit.perSecond * dt);
      for (; due >= 1; due -= 1) this.out.play(emit.fx, at);
      worn.emitted.set(name, due);
    }
  }

  /** `id` left: take off whatever it wore. */
  remove(id: number): void {
    const worn = this.worn.get(id);
    if (!worn) return;
    for (const part of worn.parts.values()) disposePart(part);
    this.worn.delete(id);
  }
}
