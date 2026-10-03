import * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { clone as cloneSkinned } from "three/addons/utils/SkeletonUtils.js";
import type { Manifest } from "../assets/manifest";
import type { Anim } from "../protocol/Anim";
import type { ClassId } from "../protocol/ClassId";
import { partVisible } from "./appearance";
import { DEATH, IDLE, MEDIUM_ACTIONS, RUN } from "./clips";
import type { EntityView, ViewFactory } from "./entityView";
import { HANDS, HELD_ROTATION, LOADOUT } from "./loadout";
import type { PropLibrary } from "./props";

const FADE = 0.15;
const QUICK_FADE = 0.06;
/** Action clips are sped up so none outlasts the server's lock by much. */
const MAX_ACTION_SECONDS = 0.7;

// GLTFLoader strips the dot from the KayKit bone names "handslot.r" / "handslot.l".
const HAND_BONES = { right: "handslotr", left: "handslotl" } as const;

export class CharacterView implements EntityView {
  object: THREE.Object3D;
  private mixer: THREE.AnimationMixer;
  private clips: Map<string, THREE.AnimationClip>;
  private actions: Record<Anim, string>;
  private idle: THREE.AnimationAction;
  private run: THREE.AnimationAction;
  /** The looping animation wanted right now: idle or run. */
  private base: THREE.AnimationAction;
  /** The action or death animation playing over the base, if any. */
  private overlay: THREE.AnimationAction | null = null;
  private moving = false;
  private dead = false;

  constructor(model: THREE.Object3D, clips: Map<string, THREE.AnimationClip>, actions: Record<Anim, string>) {
    this.actions = actions;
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
    this.overlayWith(this.actions[anim], QUICK_FADE, MAX_ACTION_SECONDS);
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

/** Hangs held models on the hand bones so they follow every animation. */
export function attachHeld(model: THREE.Object3D, held: { right?: string; left?: string }, props: PropLibrary): void {
  for (const hand of ["right", "left"] as const) {
    const name = held[hand];
    const weapon = name ? props.get(name) : undefined;
    const bone = model.getObjectByName(HAND_BONES[hand]);
    if (!weapon || !bone) continue;
    const copy = weapon.clone();
    const turn = HELD_ROTATION[name as string];
    if (turn) copy.rotation.set(...turn);
    bone.add(copy);
  }
}

/** Loads every class model and its colour schemes once, then clones per entity. */
export async function loadCharacterFactory(
  manifest: Manifest,
  loader: GLTFLoader,
  props: PropLibrary,
  clips: Map<string, THREE.AnimationClip>,
): Promise<ViewFactory> {
  const classes = Object.keys(manifest.characters) as ClassId[];
  const textureLoader = new THREE.TextureLoader();
  const [models, textures] = await Promise.all([
    Promise.all(classes.map((cls) => loader.loadAsync(`/assets/${manifest.characters[cls]}`))),
    Promise.all(
      classes.map((cls) =>
        Promise.all((manifest.character_textures[cls] ?? []).map((path) => textureLoader.loadAsync(`/assets/${path}`))),
      ),
    ),
  ]);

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

  return (appearance, held) => {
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
    const hands = HANDS[appearance.class];
    const inHands: { right?: string; left?: string } = held ? {} : LOADOUT[appearance.class];
    if (held) {
      inHands[hands.weapon] = held.weapon;
      if (hands.offhand) inHands[hands.offhand] = held.offhand;
    }
    attachHeld(model, inHands, props);
    return new CharacterView(model, clips, MEDIUM_ACTIONS);
  };
}
