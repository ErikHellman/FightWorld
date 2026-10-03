import type * as THREE from "three";
import type { ClassId } from "../protocol/ClassId";

export interface EntityView {
  object: THREE.Object3D;
  setMoving(moving: boolean): void;
  update(dt: number): void;
}

export type ViewFactory = (cls: ClassId) => EntityView;
