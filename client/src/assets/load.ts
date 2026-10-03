import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { loadCharacterFactory } from "../render/characters";
import type { ViewFactory } from "../render/entityView";
import { type PropLibrary, loadProps } from "../render/props";
import type { Manifest } from "./manifest";

export interface Assets {
  characters: ViewFactory;
  props: PropLibrary;
}

export async function loadAssets(): Promise<Assets> {
  const manifest = (await (await fetch("/assets/manifest.json")).json()) as Manifest;
  const loader = new GLTFLoader();
  const [characters, props] = await Promise.all([
    loadCharacterFactory(manifest, loader),
    loadProps(manifest.models, loader),
  ]);
  return { characters, props };
}
