import type * as THREE from "three";
import type { Reaction } from "../feel/hits";
import type { Anim } from "../protocol/Anim";
import type { Appearance } from "../protocol/Appearance";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { Glow } from "./reactions";

export interface EntityView {
  object: THREE.Object3D;
  setMoving(moving: boolean): void;
  /** Plays a one-off action over the idle or run, paced so its blow shows `hitAt` seconds in and it ends at `lock`. */
  /** `clip` plays in place of the action's own clip, when the rig has it (a roll's direction). */
  playAction(anim: Anim, hitAt: number, lock: number, clip?: string): void;
  /** Blends a predicted action the server refused back to the idle or run. */
  cancelAction(): void;
  /** How tall the body stands, for what hangs over its head. */
  readonly height: number;
  /** A glow over the body from its statuses; null for none. A flash or tint shows over it. */
  glow(glow: Glow | null): void;
  /** Sways as if dazed, or stops. */
  wobble(on: boolean): void;
  /** How see-through its statuses make it, 1 for solid. */
  setOpacity(opacity: number): void;
  /** Falls down, or gets back up. */
  setDead(dead: boolean): void;
  /** Lights up for a moment in `color`, as when struck. */
  flash(color: number): void;
  /** Tints the body `color` for `seconds`, fading; a flash shows over it. */
  tint(color: number, seconds: number): void;
  /** Holds the animation still for `seconds` (hit-stop); the longest request wins. */
  freeze(seconds: number): void;
  /** Shows being hit: a flinch or brace over the current animation, or a full stagger. */
  react(reaction: Reaction): void;
  update(dt: number): void;
}

/** What a player holds, by manifest model name. */
export interface Held {
  weapon?: string;
  offhand?: string;
}

/** Without `held`, a character holds what the class preview shows. */
export type ViewFactory = (appearance: Appearance, held?: Held) => EntityView;

export type MonsterFactory = (kind: MonsterKind) => EntityView;
