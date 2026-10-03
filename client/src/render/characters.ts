import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { clone as cloneSkinned } from "three/addons/utils/SkeletonUtils.js";
import type { ClassId } from "../protocol/ClassId";
import type { EntityView, ViewFactory } from "./entityView";

interface Manifest {
  characters: Record<ClassId, string>;
  animations: string[];
}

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

/** Loads every class model and the shared Rig_Medium clips once, then clones per entity. */
export async function loadCharacterFactory(): Promise<ViewFactory> {
  const manifest = (await (await fetch("/assets/manifest.json")).json()) as Manifest;
  const loader = new GLTFLoader();

  const clips = new Map<string, THREE.AnimationClip>();
  const classes = Object.keys(manifest.characters) as ClassId[];
  const [animFiles, models] = await Promise.all([
    Promise.all(manifest.animations.map((path) => loader.loadAsync(`/assets/${path}`))),
    Promise.all(classes.map((cls) => loader.loadAsync(`/assets/${manifest.characters[cls]}`))),
  ]);
  for (const file of animFiles) {
    for (const clip of file.animations) clips.set(clip.name, clip);
  }
  for (const name of [IDLE, RUN]) {
    if (!clips.has(name)) throw new Error(`Animation clip ${name} not found in imported assets`);
  }

  const templates = new Map<ClassId, THREE.Object3D>();
  classes.forEach((cls, i) => templates.set(cls, models[i].scene));

  return (cls) => new CharacterView(cloneSkinned(templates.get(cls)!), clips);
}
