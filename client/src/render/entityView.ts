import type * as THREE from "three";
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
  update(dt: number): void;
}

export type ViewFactory = (appearance: Appearance) => EntityView;

export type MonsterFactory = (kind: MonsterKind) => EntityView;
