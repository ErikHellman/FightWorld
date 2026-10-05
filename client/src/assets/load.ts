import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { loadCharacterFactory } from "../render/characters";
import { LARGE_ACTIONS, MEDIUM_ACTIONS, MEDIUM_EXTRAS, loadClips, requiredClips } from "../render/clips";
import type { EntityView, MonsterFactory, ViewFactory } from "../render/entityView";
import { loadMonsterFactory } from "../render/monsters";
import { loadNpcFactory } from "../render/npcs";
import { type PropLibrary, loadProps } from "../render/props";
import type { Manifest } from "./manifest";

export interface Assets {
  characters: ViewFactory;
  monsters: MonsterFactory;
  props: PropLibrary;
  /** A scenery character by its name in the manifest's `npcs`. */
  npc: (name: string) => EntityView;
}

export async function loadAssets(): Promise<Assets> {
  const manifest = (await (await fetch("/assets/manifest.json")).json()) as Manifest;
  const loader = new GLTFLoader();
  const [props, medium, large] = await Promise.all([
    loadProps(manifest.models, loader),
    loadClips(manifest.animations, loader, [...requiredClips(MEDIUM_ACTIONS), ...MEDIUM_EXTRAS]),
    loadClips(manifest.large_animations, loader, requiredClips(LARGE_ACTIONS)),
  ]);
  const [characters, monsters, npc] = await Promise.all([
    loadCharacterFactory(manifest, loader, props, medium),
    loadMonsterFactory(manifest, loader, props, { medium, large }),
    loadNpcFactory(manifest.npcs, loader, medium),
  ]);
  return { characters, monsters, props, npc };
}
