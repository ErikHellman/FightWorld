import * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { clone as cloneSkinned } from "three/addons/utils/SkeletonUtils.js";
import type { Manifest } from "../assets/manifest";
import type { Reaction } from "../feel/hits";
import type { Anim } from "../protocol/Anim";
import type { ClassId } from "../protocol/ClassId";
import { partVisible } from "./appearance";
import { CONTACT, DEATH, DEATHS, DEFAULT_CONTACT, IDLE, MEDIUM_ACTIONS, RUN, SPAWN, actionPace } from "./clips";
import { addDissolve } from "./dissolve";
import type { EntityView, ViewFactory } from "./entityView";
import { HANDS, HELD_ROTATION, LOADOUT } from "./loadout";
import type { PropLibrary } from "./props";
import type { DeathStyle, Emissive, Glow } from "./reactions";
import {
  FLASH_SECONDS,
  TINT_LEVEL,
  consumeFreeze,
  emissiveFor,
  flashLevel,
  STANDING,
  afterDeath,
  sameGlow,
  showEmissive,
  upperBodyAdditive,
  wobbleAt,
} from "./reactions";

const FADE = 0.15;
const QUICK_FADE = 0.06;
const CANCEL_FADE = 0.1;

/** Upper-body additive versions of the hit clips, made once per clip set. */
const additiveCache = new WeakMap<Map<string, THREE.AnimationClip>, Map<string, THREE.AnimationClip>>();
function additive(clips: Map<string, THREE.AnimationClip>, name: string): THREE.AnimationClip | undefined {
  let made = additiveCache.get(clips);
  if (!made) {
    made = new Map();
    additiveCache.set(clips, made);
  }
  let clip = made.get(name);
  if (!clip) {
    const source = clips.get(name);
    if (!source) return undefined;
    clip = upperBodyAdditive(source);
    made.set(name, clip);
  }
  return clip;
}
/** Additive reactions play this much faster than authored, so they read as a jolt. */
const REACT_SPEED = 1.6;

// GLTFLoader strips the dot from the KayKit bone names "handslot.r" / "handslot.l".
const HAND_BONES = { right: "handslotr", left: "handslotl" } as const;

export class CharacterView implements EntityView {
  object: THREE.Object3D;
  readonly height: number;
  /** Between `object` (placed and turned by the game) and the model: sways and sinks. */
  private body: THREE.Group;
  private statusGlow: Glow | null = null;
  private wobbling = false;
  private wobbleTime = 0;
  private statusOpacity = 1;
  private shownOpacity = 1;
  private deathStyle: DeathStyle;
  /** Seconds since the body fell; null while alive. */
  private deathAge: number | null = null;
  private dissolve = { value: 0 };
  private mixer: THREE.AnimationMixer;
  private clips: Map<string, THREE.AnimationClip>;
  private actions: Record<Anim, string>;
  private idle: THREE.AnimationAction;
  private run: THREE.AnimationAction;
  /** The looping animation wanted right now: idle or run. */
  private base: THREE.AnimationAction;
  /** The action or death animation playing over the base, if any. */
  private overlay: THREE.AnimationAction | null = null;
  /** The action clip's speed after its contact frame, applied once it gets there. */
  private pace: { action: THREE.AnimationAction; contactAt: number; after: number } | null = null;
  private moving = false;
  private dead = false;
  /** This view's own materials, so a flash lights this character only. */
  private materials: { material: THREE.MeshStandardMaterial; original: Emissive; transparent: boolean }[] = [];
  private flashLeft = 0;
  private flashColor = 0;
  private frozen = 0;
  private tintColor = 0;
  private tintLeft = 0;
  private tintSeconds = 1;
  /** The emissive last written, so materials are only touched when it changes. */
  private shown: Glow | null = null;

  constructor(
    model: THREE.Object3D,
    clips: Map<string, THREE.AnimationClip>,
    actions: Record<Anim, string>,
    death: DeathStyle = "sink",
  ) {
    this.deathStyle = death;
    this.actions = actions;
    this.object = new THREE.Group();
    this.body = new THREE.Group();
    this.object.add(this.body);
    this.body.add(model);
    model.updateMatrixWorld(true);
    const top = new THREE.Box3().setFromObject(model).max.y;
    this.height = Number.isFinite(top) && top > 0.5 ? top : 2;
    this.clips = clips;
    this.mixer = new THREE.AnimationMixer(model);
    this.idle = this.mixer.clipAction(clips.get(IDLE)!);
    this.run = this.mixer.clipAction(clips.get(RUN)!);
    this.base = this.idle;
    this.idle.play();
    this.mixer.addEventListener("finished", (e) => {
      if (e.action.blendMode === THREE.AdditiveAnimationBlendMode) {
        e.action.stop();
        return;
      }
      if (e.action !== this.overlay || this.dead) return;
      this.overlay.fadeOut(FADE);
      this.base.reset().fadeIn(FADE).play();
      this.overlay = null;
    });
    model.traverse((node) => {
      if (!(node instanceof THREE.Mesh)) return;
      const own = (node.material as THREE.MeshStandardMaterial).clone();
      node.material = own;
      if (death === "dissolve") addDissolve(own, this.dissolve);
      // Remember the material's own glow (the Epic staves have one) to restore after a flash.
      this.materials.push({
        material: own,
        original: { emissive: own.emissive.clone(), emissiveIntensity: own.emissiveIntensity },
        transparent: own.transparent,
      });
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

  private overlayWith(name: string, fade: number, timeScale: number): THREE.AnimationAction | null {
    const clip = this.clips.get(name);
    if (!clip) return null;
    const action = this.mixer.clipAction(clip);
    action.setLoop(THREE.LoopOnce, 1);
    action.clampWhenFinished = true;
    action.timeScale = timeScale;
    (this.overlay ?? this.base).fadeOut(fade);
    action.reset().fadeIn(fade).play();
    this.overlay = action;
    this.pace = null;
    return action;
  }

  playAction(anim: Anim, hitAt: number, lock: number, clip?: string): void {
    if (this.dead) return;
    const name = clip && this.clips.has(clip) ? clip : this.actions[anim];
    const played = this.clips.get(name);
    if (!played) return;
    const pace = actionPace(played.duration, CONTACT[name] ?? DEFAULT_CONTACT, hitAt, lock);
    const action = this.overlayWith(name, QUICK_FADE, pace.before);
    if (action && pace.after !== pace.before) this.pace = { action, contactAt: pace.contactAt, after: pace.after };
  }

  cancelAction(): void {
    if (this.dead || !this.overlay) return;
    this.overlay.fadeOut(CANCEL_FADE);
    this.base.reset().fadeIn(CANCEL_FADE).play();
    this.overlay = null;
    this.pace = null;
  }

  setDead(dead: boolean): void {
    if (dead === this.dead) return;
    this.dead = dead;
    if (dead) {
      this.deathAge = 0;
      const deaths = DEATHS.filter((name) => this.clips.has(name));
      this.overlayWith(deaths[Math.floor(Math.random() * deaths.length)] ?? DEATH, FADE, 1);
      return;
    }
    this.deathAge = null;
    this.overlay?.fadeOut(FADE);
    this.overlay = null;
    // Back up out of the ground where the rig can; the finished handler returns to the base.
    if (this.clips.has(SPAWN)) this.overlayWith(SPAWN, QUICK_FADE, 1);
    else this.base.reset().fadeIn(FADE).play();
  }


  flash(color: number): void {
    this.flashColor = color;
    this.flashLeft = FLASH_SECONDS;
    this.showGlow();
  }

  glow(glow: Glow | null): void {
    this.statusGlow = glow;
  }

  wobble(on: boolean): void {
    this.wobbling = on;
  }

  setOpacity(opacity: number): void {
    this.statusOpacity = opacity;
  }

  /** Draws every material at `opacity`, see-through below 1. */
  private applyOpacity(opacity: number): void {
    if (opacity === this.shownOpacity) return;
    this.shownOpacity = opacity;
    for (const { material, transparent } of this.materials) {
      const see = transparent || opacity < 1;
      if (material.transparent !== see) {
        material.transparent = see;
        material.needsUpdate = true;
      }
      material.opacity = opacity;
      material.depthWrite = opacity >= 1;
    }
  }

  tint(color: number, seconds: number): void {
    this.tintColor = color;
    this.tintLeft = seconds;
    this.tintSeconds = Math.max(seconds, 1e-3);
  }

  freeze(seconds: number): void {
    this.frozen = Math.max(this.frozen, seconds);
  }

  react(reaction: Reaction): void {
    if (this.dead) return;
    if (reaction === "stagger") {
      this.overlayWith("Hit_A", QUICK_FADE, 1);
      return;
    }
    const names = reaction === "block" ? ["Melee_Block_Hit"] : this.clips.has("Hit_B") ? ["Hit_A", "Hit_B"] : ["Hit_A"];
    const clip = additive(this.clips, names[Math.floor(Math.random() * names.length)]!);
    if (!clip) return;
    const action = this.mixer.clipAction(clip, undefined, THREE.AdditiveAnimationBlendMode);
    action.setLoop(THREE.LoopOnce, 1);
    action.timeScale = REACT_SPEED;
    action.reset().play();
  }

  update(dt: number): void {
    const { frozen, play } = consumeFreeze(this.frozen, dt);
    this.frozen = frozen;
    this.mixer.update(play);
    if (this.pace && this.pace.action.time >= this.pace.contactAt) {
      this.pace.action.timeScale = this.pace.after;
      this.pace = null;
    }
    this.flashLeft = Math.max(0, this.flashLeft - dt);
    this.tintLeft = Math.max(0, this.tintLeft - dt);
    this.showGlow();
    this.wobbleTime = this.wobbling ? this.wobbleTime + dt : 0;
    const sway = this.wobbling ? wobbleAt(this.wobbleTime) : { x: 0, z: 0 };
    this.body.rotation.x = sway.x;
    this.body.rotation.z = sway.z;
    if (this.deathAge !== null) this.deathAge += dt;
    const remains = this.deathAge === null ? STANDING : afterDeath(this.deathAge, this.deathStyle);
    this.body.position.y = -remains.sink;
    this.dissolve.value = remains.dissolve;
    this.body.visible = remains.opacity > 0 && remains.dissolve < 1;
    this.applyOpacity(this.statusOpacity * remains.opacity);
  }

  /** Writes the strongest glow wanted now, or the materials' own once none is. */
  private showGlow(): void {
    const glow = emissiveFor(
      { color: this.flashColor, level: flashLevel(this.flashLeft) },
      { color: this.tintColor, level: TINT_LEVEL * (this.tintLeft / this.tintSeconds) },
      this.statusGlow,
    );
    if (sameGlow(glow, this.shown)) return;
    this.shown = glow;
    for (const { material, original } of this.materials) showEmissive(material, original, glow?.color ?? 0, glow?.level ?? 0);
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

  // One recoloured material per (original material, scheme): a template each character view clones.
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
