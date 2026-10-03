import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { loadCharacterFactory } from "../render/characters";
import { LARGE_ACTIONS, MEDIUM_ACTIONS, loadClips, requiredClips } from "../render/clips";
import type { MonsterFactory, ViewFactory } from "../render/entityView";
import { loadMonsterFactory } from "../render/monsters";
import { type PropLibrary, loadProps } from "../render/props";
import type { Manifest } from "./manifest";

export interface Assets {
  characters: ViewFactory;
  monsters: MonsterFactory;
  props: PropLibrary;
}

export async function loadAssets(): Promise<Assets> {
  const manifest = (await (await fetch("/assets/manifest.json")).json()) as Manifest;
  const loader = new GLTFLoader();
  const [props, medium, large] = await Promise.all([
    loadProps(manifest.models, loader),
    loadClips(manifest.animations, loader, requiredClips(MEDIUM_ACTIONS)),
    loadClips(manifest.large_animations, loader, requiredClips(LARGE_ACTIONS)),
  ]);
  const [characters, monsters] = await Promise.all([
    loadCharacterFactory(manifest, loader, props, medium),
    loadMonsterFactory(manifest, loader, props, { medium, large }),
  ]);
  return { characters, monsters, props };
}
