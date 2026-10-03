import type * as THREE from "three";
import type { Appearance } from "../protocol/Appearance";

export interface EntityView {
  object: THREE.Object3D;
  setMoving(moving: boolean): void;
  update(dt: number): void;
}

export type ViewFactory = (appearance: Appearance) => EntityView;
