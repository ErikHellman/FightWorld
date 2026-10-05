import * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { clone as cloneSkinned } from "three/addons/utils/SkeletonUtils.js";
import type { Manifest } from "../assets/manifest";
import type { MonsterKind } from "../protocol/MonsterKind";
import { CharacterView, attachHeld } from "./characters";
import { LARGE_ACTIONS, MEDIUM_ACTIONS, type Rig } from "./clips";
import type { MonsterFactory } from "./entityView";
import { MONSTER_LOADOUT } from "./loadout";
import type { PropLibrary } from "./props";

interface Template {
  model: THREE.Object3D;
  rig: Rig;
}

/** Gives every material of a model that shipped without one this texture. */
function applyTexture(model: THREE.Object3D, texture: THREE.Texture): void {
  // Match how GLTFLoader sets up the texture inside a model.
  texture.flipY = false;
  texture.colorSpace = THREE.SRGBColorSpace;
  model.traverse((node) => {
    if (!(node instanceof THREE.Mesh)) return;
    const material = (node.material as THREE.MeshStandardMaterial).clone();
    material.map = texture;
    material.needsUpdate = true;
    node.material = material;
  });
}

/** Loads every monster model once and clones it per monster, animated with its rig's clips. */
export async function loadMonsterFactory(
  manifest: Manifest,
  loader: GLTFLoader,
  props: PropLibrary,
  clips: Record<Rig, Map<string, THREE.AnimationClip>>,
): Promise<MonsterFactory> {
  const textureLoader = new THREE.TextureLoader();
  const kinds = Object.keys(manifest.monsters) as MonsterKind[];
  const loaded = await Promise.all(
    kinds.map(async (kind): Promise<[MonsterKind, Template]> => {
      const asset = manifest.monsters[kind];
      const [gltf, texture] = await Promise.all([
        loader.loadAsync(`/assets/${asset.model}`),
        asset.texture ? textureLoader.loadAsync(`/assets/${asset.texture}`) : Promise.resolve(null),
      ]);
      if (texture) applyTexture(gltf.scene, texture);
      return [kind, { model: gltf.scene, rig: asset.rig }];
    }),
  );
  const templates = new Map(loaded);
  return (kind) => {
    const template = templates.get(kind);
    if (!template) throw new Error(`Monster ${kind} is not in the asset manifest`);
    const model = cloneSkinned(template.model);
    attachHeld(model, MONSTER_LOADOUT[kind], props);
    const actions = template.rig === "large" ? LARGE_ACTIONS : MEDIUM_ACTIONS;
    return new CharacterView(model, clips[template.rig], actions, "dissolve");
  };
}
