import * as THREE from "three";
import type { WorldData } from "../protocol/WorldData";
import type { PropLibrary } from "./props";

/** The bridges the server placed, each standing on its banks. */
export function buildBridges(world: WorldData, props: PropLibrary): THREE.Group {
  const group = new THREE.Group();
  for (const b of world.bridges) {
    const template = props.get(world.models[b.model]?.name ?? "");
    if (!template) continue;
    const copy = template.clone();
    copy.position.set(b.x, b.base, b.z);
    copy.rotation.y = b.rot;
    copy.scale.setScalar(b.scale);
    group.add(copy);
  }
  return group;
}
