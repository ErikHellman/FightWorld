import * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { clone as cloneSkinned } from "three/addons/utils/SkeletonUtils.js";
import type { Manifest } from "../assets/manifest";
import type { ClassId } from "../protocol/ClassId";
import { partVisible } from "./appearance";
import type { EntityView, ViewFactory } from "./entityView";

const IDLE = "Idle_A";
const RUN = "Running_A";
const FADE_SECONDS = 0.15;

class CharacterView implements EntityView {
  object: THREE.Object3D;
  private mixer: THREE.AnimationMixer;
  private idle: THREE.AnimationAction;
  private run: THREE.AnimationAction;
  private moving = false;

  constructor(model: THREE.Object3D, clips: Map<string, THREE.AnimationClip>) {
    this.object = new THREE.Group();
    this.object.add(model);
    this.mixer = new THREE.AnimationMixer(model);
    this.idle = this.mixer.clipAction(clips.get(IDLE)!);
    this.run = this.mixer.clipAction(clips.get(RUN)!);
    this.idle.play();
  }

  setMoving(moving: boolean): void {
    if (moving === this.moving) return;
    this.moving = moving;
    const from = moving ? this.idle : this.run;
    const to = moving ? this.run : this.idle;
    to.reset().play();
    from.crossFadeTo(to, FADE_SECONDS, false);
  }

  update(dt: number): void {
    this.mixer.update(dt);
  }
}

/** Loads every class model, its colour schemes and the shared Rig_Medium clips once, then clones per entity. */
export async function loadCharacterFactory(manifest: Manifest, loader: GLTFLoader): Promise<ViewFactory> {
  const clips = new Map<string, THREE.AnimationClip>();
  const classes = Object.keys(manifest.characters) as ClassId[];
  const textureLoader = new THREE.TextureLoader();
  const [animFiles, models, textures] = await Promise.all([
    Promise.all(manifest.animations.map((path) => loader.loadAsync(`/assets/${path}`))),
    Promise.all(classes.map((cls) => loader.loadAsync(`/assets/${manifest.characters[cls]}`))),
    Promise.all(
      classes.map((cls) =>
        Promise.all((manifest.character_textures[cls] ?? []).map((path) => textureLoader.loadAsync(`/assets/${path}`))),
      ),
    ),
  ]);
  for (const file of animFiles) {
    for (const clip of file.animations) clips.set(clip.name, clip);
  }
  for (const name of [IDLE, RUN]) {
    if (!clips.has(name)) throw new Error(`Animation clip ${name} not found in imported assets`);
  }

  const templates = new Map<ClassId, THREE.Object3D>();
  const schemes = new Map<ClassId, THREE.Texture[]>();
  classes.forEach((cls, i) => {
    templates.set(cls, models[i].scene);
    for (const texture of textures[i]) {
      // Match how GLTFLoader sets up the texture inside the model.
      texture.flipY = false;
      texture.colorSpace = THREE.SRGBColorSpace;
    }
    schemes.set(cls, textures[i]);
  });

  // One recoloured material per (original material, scheme), shared by every character using it.
  const recoloured = new Map<string, THREE.Material>();

  return (appearance) => {
    const model = cloneSkinned(templates.get(appearance.class)!);
    const texture = schemes.get(appearance.class)?.[appearance.color_scheme - 1];
    model.traverse((node) => {
      if (!(node instanceof THREE.Mesh)) return;
      node.visible = partVisible(node.name, appearance);
      if (!texture) return;
      const base = node.material as THREE.MeshStandardMaterial;
      const key = `${base.uuid}:${appearance.color_scheme}`;
      let material = recoloured.get(key);
      if (!material) {
        const copy = base.clone();
        copy.map = texture;
        material = copy;
        recoloured.set(key, material);
      }
      node.material = material;
    });
    return new CharacterView(model, clips);
  };
}
