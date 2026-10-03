import * as THREE from "three";
import type { TavernData } from "../protocol/TavernData";
import type { EntityView } from "./entityView";
import type { PropLibrary } from "./props";

/** Tops of the tables and of the bar, from the Dungeon Pack models. */
const TABLE_TOP = 1;
const BAR_TOP = 1;
const TORCH_HEIGHT = 2.6;

export interface TavernView {
  group: THREE.Group;
  update(dt: number): void;
}

function put(group: THREE.Group, props: PropLibrary, name: string, x: number, y: number, z: number, rot = 0): void {
  const template = props.get(name);
  if (!template) return;
  const copy = template.clone();
  copy.position.set(x, y, z);
  copy.rotation.y = rot;
  group.add(copy);
}

/**
 * What the server's placements cannot say: things standing on tables and the bar, torches on the
 * walls, warm light, and the innkeeper behind the bar. Offsets match tavern_room in crates/game/src/layout.rs.
 */
export function buildTavern(t: TavernData, props: PropLibrary, innkeeper: EntityView): TavernView {
  const group = new THREE.Group();
  for (const [dx, dz] of [[-5, -2], [4, -3], [6, 2]]) put(group, props, "candle_lit", t.x + dx, TABLE_TOP, t.z + dz);
  for (const dx of [-4.6, -0.4, 1.3]) put(group, props, "bottle_A_brown", t.x + dx, BAR_TOP, t.z + 4.5);
  const inner = t.wall + 0.05;
  for (const dz of [-4, 4]) {
    put(group, props, "torch_mounted", t.x - t.half_width + inner, TORCH_HEIGHT, t.z + dz, Math.PI / 2);
    put(group, props, "torch_mounted", t.x + t.half_width - inner, TORCH_HEIGHT, t.z + dz, -Math.PI / 2);
  }
  for (const [dx, dz] of [[-5, -2], [4, 0], [-2, 5]]) {
    const light = new THREE.PointLight(0xffb066, 30, 16, 2);
    light.position.set(t.x + dx, 3.2, t.z + dz);
    group.add(light);
  }
  innkeeper.object.position.set(t.innkeeper_x, 0, t.innkeeper_z);
  innkeeper.object.rotation.y = t.innkeeper_facing;
  group.add(innkeeper.object);
  return { group, update: (dt) => innkeeper.update(dt) };
}
