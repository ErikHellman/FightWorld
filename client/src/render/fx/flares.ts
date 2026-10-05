import * as THREE from "three";
import { CappedList } from "./pool";
import { type TextureId, fxTexture } from "./textures";

/** A column of light at its brightest: added light, so anything stronger washes out to white. */
const BEAM_OPACITY = 0.5;

/** At most this many sprites and light columns at once. */
export const FLARE_CAP = 160;

export interface FlareSpec {
  texture: TextureId;
  color: number;
  /** Size in metres at birth and at death. */
  size: readonly [number, number];
  life: number;
  /** Metres per second it rises. */
  rise: number;
  /** Radians per second it turns. */
  spin: number;
  additive: boolean;
}

interface Flare {
  object: THREE.Sprite | THREE.Mesh;
  material: THREE.SpriteMaterial | THREE.MeshBasicMaterial;
  age: number;
  life: number;
  size: readonly [number, number];
  rise: number;
  spin: number;
  beam: boolean;
}

let beamGeometry: THREE.CylinderGeometry | null = null;

/** Short-lived camera-facing sprites and columns of light. */
export class Flares {
  private list: CappedList<Flare>;
  private scene: THREE.Scene;

  constructor(scene: THREE.Scene, capacity = FLARE_CAP) {
    this.scene = scene;
    this.list = new CappedList(capacity, (f) => {
      scene.remove(f.object);
      f.material.dispose();
    });
  }

  sprite(spec: FlareSpec, x: number, y: number, z: number): void {
    const material = new THREE.SpriteMaterial({
      map: fxTexture(spec.texture),
      color: spec.color,
      transparent: true,
      depthWrite: false,
      blending: spec.additive ? THREE.AdditiveBlending : THREE.NormalBlending,
    });
    const sprite = new THREE.Sprite(material);
    sprite.position.set(x, y, z);
    sprite.scale.setScalar(spec.size[0]);
    this.scene.add(sprite);
    this.list.add({ object: sprite, material, age: 0, life: spec.life, size: spec.size, rise: spec.rise, spin: spec.spin, beam: false });
  }

  /** A column of light `height` metres tall standing on (x, y, z). */
  beam(color: number, radius: number, height: number, life: number, x: number, y: number, z: number): void {
    beamGeometry ??= new THREE.CylinderGeometry(1, 1, 1, 20, 1, true).translate(0, 0.5, 0);
    const material = new THREE.MeshBasicMaterial({
      map: fxTexture("beam"),
      color,
      transparent: true,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
    });
    const mesh = new THREE.Mesh(beamGeometry, material);
    mesh.position.set(x, y, z);
    mesh.scale.set(0.01, height, 0.01);
    this.scene.add(mesh);
    this.list.add({ object: mesh, material, age: 0, life, size: [radius, radius], rise: 0, spin: 0, beam: true });
  }

  update(dt: number): void {
    for (const f of this.list.items) {
      f.age += dt;
      const k = Math.min(1, f.age / f.life);
      if (f.beam) {
        // Widens in quickly, holds, then fades over its second half.
        const width = f.size[0] * Math.min(1, k / 0.15);
        f.object.scale.x = width;
        f.object.scale.z = width;
        f.material.opacity = BEAM_OPACITY * (1 - Math.max(0, (k - 0.5) / 0.5));
      } else {
        f.object.scale.setScalar(f.size[0] + (f.size[1] - f.size[0]) * k);
        f.object.position.y += f.rise * dt;
        (f.material as THREE.SpriteMaterial).rotation += f.spin * dt;
        f.material.opacity = 1 - k;
      }
    }
    this.list.retain((f) => f.age < f.life);
  }
}
