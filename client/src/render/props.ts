import * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import type { Placement } from "../protocol/Placement";
import type { WorldData } from "../protocol/WorldData";
import type { Heightfield } from "../world/heightfield";
import { withFade } from "./fade";

/** Loaded world models by manifest name. */
export type PropLibrary = Map<string, THREE.Object3D>;

/** Instances are grouped into square chunks so off-screen chunks are culled. */
const CHUNK = 96;
const UP = new THREE.Vector3(0, 1, 0);

export async function loadProps(models: Record<string, string>, loader: GLTFLoader): Promise<PropLibrary> {
  const entries = await Promise.all(
    Object.entries(models).map(async ([name, path]) => [name, (await loader.loadAsync(`/assets/${path}`)).scene] as const),
  );
  return new Map(entries);
}

/** One InstancedMesh per model mesh per chunk, for every placement the server sent. */
export function buildProps(world: WorldData, hf: Heightfield, library: PropLibrary): THREE.Group {
  const group = new THREE.Group();
  const buckets = new Map<string, Placement[]>();
  for (const p of world.placements) {
    const key = `${p.model}:${Math.floor(p.x / CHUNK)}:${Math.floor(p.z / CHUNK)}`;
    const bucket = buckets.get(key);
    if (bucket) bucket.push(p);
    else buckets.set(key, [p]);
  }

  const fading = new Map<THREE.Material, THREE.Material>();
  const warned = new Set<string>();
  const place = new THREE.Matrix4();
  const matrix = new THREE.Matrix4();
  const rotation = new THREE.Quaternion();
  const translation = new THREE.Vector3();
  const scale = new THREE.Vector3();

  for (const placements of buckets.values()) {
    const def = world.models[placements[0].model];
    const template = library.get(def.name);
    if (!template) {
      if (!def.name.startsWith("proc_") && !warned.has(def.name)) {
        warned.add(def.name);
        console.warn(`World model "${def.name}" is not in the asset manifest; skipping it.`);
      }
      continue;
    }
    template.updateMatrixWorld(true);
    template.traverse((node) => {
      if (!(node instanceof THREE.Mesh)) return;
      let material = node.material as THREE.Material;
      if (def.fade) {
        const faded = fading.get(material) ?? withFade(material);
        fading.set(material, faded);
        material = faded;
      }
      const instances = new THREE.InstancedMesh(node.geometry, material, placements.length);
      placements.forEach((p, i) => {
        translation.set(p.x, hf.heightAt(p.x, p.z), p.z);
        rotation.setFromAxisAngle(UP, p.rot);
        scale.setScalar(p.scale);
        place.compose(translation, rotation, scale);
        instances.setMatrixAt(i, matrix.multiplyMatrices(place, node.matrixWorld));
      });
      instances.instanceMatrix.needsUpdate = true;
      instances.computeBoundingSphere();
      group.add(instances);
    });
  }
  return group;
}
