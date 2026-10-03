import * as THREE from "three";
import type { Event } from "../protocol/Event";
import type { ItemInfo } from "../protocol/ItemInfo";
import { coinModel, itemLabel } from "../ui/items";
import type { PropLibrary } from "./props";

/** Mirrors PICKUP_RANGE in crates/game/src/world/drops.rs. */
export const PICKUP_RANGE = 2.5;
/** Every drop is drawn about this big, whatever its model's size. */
const DROP_SIZE = 0.7;

interface Spot {
  id: number;
  x: number;
  z: number;
  label: string;
}

/** The closest of `drops` within `PICKUP_RANGE` of (x, z). */
export function nearestDrop<T extends Spot>(drops: Iterable<T>, x: number, z: number): T | null {
  let best: T | null = null;
  let bestDistance = PICKUP_RANGE;
  for (const d of drops) {
    const distance = Math.hypot(d.x - x, d.z - z);
    if (distance <= bestDistance) {
      best = d;
      bestDistance = distance;
    }
  }
  return best;
}

interface Drop extends Spot {
  object: THREE.Object3D;
  age: number;
}

/** Gold and items lying on the ground, bobbing and turning so they catch the eye. */
export class Drops {
  private drops = new Map<number, Drop>();

  constructor(
    private scene: THREE.Scene,
    private heightAt: (x: number, z: number) => number,
    private props: PropLibrary,
    private items: () => ItemInfo[],
  ) {}

  handle(event: Event): void {
    if (event.type === "DropGone") {
      const drop = this.drops.get(event.id);
      if (drop) this.scene.remove(drop.object);
      this.drops.delete(event.id);
      return;
    }
    if (event.type !== "Dropped") return;
    // A repeated Dropped for the same id must not leave the first one's object in the scene.
    const old = this.drops.get(event.id);
    if (old) this.scene.remove(old.object);
    const item = event.item === null ? undefined : this.items()[event.item];
    const model = item ? item.model : coinModel(event.gold);
    const label = item ? itemLabel(item, event.count) : `${event.gold} gold`;
    const template = this.props.get(model);
    const object = new THREE.Group();
    if (template) {
      const copy = template.clone();
      const size = new THREE.Box3().setFromObject(copy).getSize(new THREE.Vector3());
      copy.scale.setScalar(DROP_SIZE / Math.max(0.01, size.x, size.y, size.z));
      object.add(copy);
    }
    this.scene.add(object);
    const drop = { id: event.id, x: event.x, z: event.z, label, object, age: Math.random() * 3 };
    this.drops.set(event.id, drop);
    this.place(drop);
  }

  private place(drop: Drop): void {
    const y = this.heightAt(drop.x, drop.z) + 0.25 + Math.sin(drop.age * 2.5) * 0.08;
    drop.object.position.set(drop.x, y, drop.z);
    drop.object.rotation.y = drop.age * 0.9;
  }

  update(dt: number): void {
    for (const drop of this.drops.values()) {
      drop.age += dt;
      this.place(drop);
    }
  }

  nearest(x: number, z: number): Spot | null {
    return nearestDrop(this.drops.values(), x, z);
  }

  dispose(): void {
    for (const drop of this.drops.values()) this.scene.remove(drop.object);
    this.drops.clear();
  }
}
