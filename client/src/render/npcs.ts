import type * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { clone as cloneSkinned } from "three/addons/utils/SkeletonUtils.js";
import { CharacterView } from "./characters";
import { MEDIUM_ACTIONS } from "./clips";
import type { EntityView } from "./entityView";

/** Scenery characters by manifest name, idling on the medium rig. */
export async function loadNpcFactory(
  npcs: Record<string, string>,
  loader: GLTFLoader,
  clips: Map<string, THREE.AnimationClip>,
): Promise<(name: string) => EntityView> {
  const loaded = await Promise.all(
    Object.entries(npcs).map(async ([name, path]) => [name, (await loader.loadAsync(`/assets/${path}`)).scene] as const),
  );
  const templates = new Map(loaded);
  return (name) => {
    const template = templates.get(name);
    if (!template) throw new Error(`NPC ${name} is not in the asset manifest`);
    return new CharacterView(cloneSkinned(template), clips, MEDIUM_ACTIONS);
  };
}
