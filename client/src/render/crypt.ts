import * as THREE from "three";
import type { CryptData } from "../protocol/CryptData";
import { cryptCenter } from "../world/crypt";
import type { PropLibrary } from "./props";

const TORCH_HEIGHT = 2.6;
/** Cold, dim light: the Crypt is darker than the tavern. */
const TORCH_LIGHT = 0x8fb0ff;
const GRAVE_LIGHT = 0x7dffb0;

export interface CryptView {
  /** The room's torches and lights: one set, moved to whichever room the player is in. */
  room: THREE.Group;
  /** Candles at the door in the graveyard, so it reads as a way in. */
  door: THREE.Group;
  /** Shows the room the player is in, or nothing outside the Crypt. */
  show(slot: number | null): void;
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
 * What the server's placements cannot say about the Crypt: torches on its walls and a few cold
 * lights. Only one room is ever lit, the player's, so the lights cost nothing anywhere else.
 * Offsets match crypt_room in crates/game/src/layout.rs.
 */
export function buildCrypt(c: CryptData, props: PropLibrary, heightAt: (x: number, z: number) => number): CryptView {
  const room = new THREE.Group();
  const inner = c.wall + 0.05;
  for (const dz of [-8, 0, 8]) {
    put(room, props, "torch_mounted", -c.half_width + inner, TORCH_HEIGHT, dz, Math.PI / 2);
    put(room, props, "torch_mounted", c.half_width - inner, TORCH_HEIGHT, dz, -Math.PI / 2);
  }
  for (const [dx, dz] of [[-6, -5], [6, 1], [-6, 1], [6, -5]]) put(room, props, "candle_lit", dx!, 0, dz! - 1.2);
  for (const [dx, dz, color] of [[0, -8, TORCH_LIGHT], [0, 2, TORCH_LIGHT], [0, 8, GRAVE_LIGHT]]) {
    const light = new THREE.PointLight(color, 18, 18, 2);
    light.position.set(dx!, 3, dz!);
    room.add(light);
  }
  room.visible = false;

  const door = new THREE.Group();
  for (const side of [-1.6, 1.6]) {
    const x = c.entrance.x + side;
    const z = c.entrance.z + 0.3;
    put(door, props, "candle_lit", x, heightAt(x, z), z);
  }
  return {
    room,
    door,
    show: (slot) => {
      room.visible = slot !== null;
      if (slot === null) return;
      const centre = cryptCenter(c, slot);
      room.position.set(centre.x, 0, centre.z);
    },
  };
}
