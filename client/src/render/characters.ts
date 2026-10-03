import * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { clone as cloneSkinned } from "three/addons/utils/SkeletonUtils.js";
import type { Manifest } from "../assets/manifest";
import type { Anim } from "../protocol/Anim";
import type { ClassId } from "../protocol/ClassId";
import { partVisible } from "./appearance";
import type { EntityView, ViewFactory } from "./entityView";
import { LOADOUT } from "./loadout";
import type { PropLibrary } from "./props";

const IDLE = "Idle_A";
const RUN = "Running_A";
const DEATH = "Death_A";
const FADE = 0.15;
const QUICK_FADE = 0.06;
/** Action clips are sped up so none outlasts the server's lock by much. */
const MAX_ACTION_SECONDS = 0.7;

const ACTION_CLIPS: Record<Anim, string> = {
  Slash: "Melee_1H_Attack_Slice_Diagonal",
  Chop: "Melee_1H_Attack_Chop",
  Spin: "Melee_2H_Attack_Spin",
  Stab: "Melee_1H_Attack_Stab",
  Block: "Melee_Block",
  Bow: "Ranged_Bow_Release",
  Gun: "Ranged_2H_Shoot",
  Cast: "Ranged_Magic_Shoot",
  CastLong: "Ranged_Magic_Spellcasting",
  Throw: "Throw",
  Dodge: "Dodge_Forward",
};

// GLTFLoader strips the dot from the KayKit bone names "handslot.r" / "handslot.l".
const HAND_BONES = { right: "handslotr", left: "handslotl" } as const;

class CharacterView implements EntityView {
  object: THREE.Object3D;
  private mixer: THREE.AnimationMixer;
  private clips: Map<string, THREE.AnimationClip>;
  private idle: THREE.AnimationAction;
  private run: THREE.AnimationAction;
  /** The looping animation wanted right now: idle or run. */
  private base: THREE.AnimationAction;
  /** The action or death animation playing over the base, if any. */
  private overlay: THREE.AnimationAction | null = null;
  private moving = false;
  private dead = false;

  constructor(model: THREE.Object3D, clips: Map<string, THREE.AnimationClip>) {
    this.object = new THREE.Group();
    this.object.add(model);
    this.clips = clips;
    this.mixer = new THREE.AnimationMixer(model);
    this.idle = this.mixer.clipAction(clips.get(IDLE)!);
    this.run = this.mixer.clipAction(clips.get(RUN)!);
    this.base = this.idle;
    this.idle.play();
    this.mixer.addEventListener("finished", (e) => {
      if (e.action !== this.overlay || this.dead) return;
      this.overlay.fadeOut(FADE);
      this.base.reset().fadeIn(FADE).play();
      this.overlay = null;
    });
  }

  setMoving(moving: boolean): void {
    if (moving === this.moving) return;
    this.moving = moving;
    const next = moving ? this.run : this.idle;
    if (!this.overlay) {
      this.base.fadeOut(FADE);
      next.reset().fadeIn(FADE).play();
    }
    this.base = next;
  }

  private overlayWith(name: string, fade: number, seconds: number | null): void {
    const clip = this.clips.get(name);
    if (!clip) return;
    const action = this.mixer.clipAction(clip);
    action.setLoop(THREE.LoopOnce, 1);
    action.clampWhenFinished = true;
    action.timeScale = seconds === null ? 1 : Math.max(1, clip.duration / seconds);
    (this.overlay ?? this.base).fadeOut(fade);
    action.reset().fadeIn(fade).play();
    this.overlay = action;
  }

  playAction(anim: Anim): void {
    if (this.dead) return;
    this.overlayWith(ACTION_CLIPS[anim], QUICK_FADE, MAX_ACTION_SECONDS);
  }

  setDead(dead: boolean): void {
    if (dead === this.dead) return;
    this.dead = dead;
    if (dead) {
      this.overlayWith(DEATH, FADE, null);
    } else {
      this.overlay?.fadeOut(FADE);
      this.overlay = null;
      this.base.reset().fadeIn(FADE).play();
    }
  }

  update(dt: number): void {
    this.mixer.update(dt);
  }
}

/** Loads every class model, its colour schemes and the shared Rig_Medium clips once, then clones per entity. */
export async function loadCharacterFactory(manifest: Manifest, loader: GLTFLoader, props: PropLibrary): Promise<ViewFactory> {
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
  for (const name of [IDLE, RUN, DEATH, ...Object.values(ACTION_CLIPS)]) {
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
    // Weapons hang on the hand bones and follow every animation.
    const held = LOADOUT[appearance.class];
    for (const hand of ["right", "left"] as const) {
      const weapon = held[hand] ? props.get(held[hand]) : undefined;
      const bone = model.getObjectByName(HAND_BONES[hand]);
      if (weapon && bone) bone.add(weapon.clone());
    }
    return new CharacterView(model, clips);
  };
}
