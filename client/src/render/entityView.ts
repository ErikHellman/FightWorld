import type * as THREE from "three";
import type { Reaction } from "../feel/hits";
import type { Anim } from "../protocol/Anim";
import type { Appearance } from "../protocol/Appearance";
import type { MonsterKind } from "../protocol/MonsterKind";

export interface EntityView {
  object: THREE.Object3D;
  setMoving(moving: boolean): void;
  /** Plays a one-off action animation over the idle or run. */
  playAction(anim: Anim): void;
  /** Falls down, or gets back up. */
  setDead(dead: boolean): void;
  /** Lights up for a moment in `color`, as when struck. */
  flash(color: number): void;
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
