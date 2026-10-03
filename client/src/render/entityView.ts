import * as THREE from "three";
import type { ClassId } from "../protocol/ClassId";

export interface EntityView {
  object: THREE.Object3D;
  setMoving(moving: boolean): void;
  update(dt: number): void;
}

export type ViewFactory = (cls: ClassId) => EntityView;

/** Placeholder until character models are loaded. */
export const capsuleFactory: ViewFactory = () => {
  const object = new THREE.Group();
  const body = new THREE.Mesh(
    new THREE.CapsuleGeometry(0.5, 1.4, 4, 12),
    new THREE.MeshLambertMaterial({ color: 0xd9534f }),
  );
  body.position.y = 1.2;
  const nose = new THREE.Mesh(new THREE.BoxGeometry(0.2, 0.2, 0.6), new THREE.MeshLambertMaterial({ color: 0x333333 }));
  nose.position.set(0, 1.6, 0.6);
  object.add(body, nose);
  return { object, setMoving: () => {}, update: () => {} };
};
