import * as THREE from "three";

const STREAKS = 1400;
/** The rain falls in a box this wide and this tall, which follows the player. */
const WIDTH = 70;
const HEIGHT = 30;
const FALL_SPEED = 34;
const STREAK_LENGTH = 1.1;
/** How far a streak leans, as if blown. */
const LEAN = 0.18;

export interface Rain {
  object: THREE.LineSegments;
  /** `level` is 0 for none to 1 for pouring; the rain falls around (x, y, z). */
  update(dt: number, level: number, x: number, y: number, z: number): void;
}

/** Streaks of rain around the player. Only for show. */
export function buildRain(): Rain {
  const offsets = new Float32Array(STREAKS * 3);
  for (let i = 0; i < STREAKS; i++) {
    offsets[i * 3] = (Math.random() - 0.5) * WIDTH;
    offsets[i * 3 + 1] = Math.random() * HEIGHT;
    offsets[i * 3 + 2] = (Math.random() - 0.5) * WIDTH;
  }
  const positions = new Float32Array(STREAKS * 6);
  const geometry = new THREE.BufferGeometry();
  const attribute = new THREE.BufferAttribute(positions, 3);
  attribute.setUsage(THREE.DynamicDrawUsage);
  geometry.setAttribute("position", attribute);
  const material = new THREE.LineBasicMaterial({ color: 0xcfe2f5, transparent: true, opacity: 0, depthWrite: false });
  const object = new THREE.LineSegments(geometry, material);
  // The streaks move every frame, so a bounding sphere would always be stale.
  object.frustumCulled = false;
  object.visible = false;

  return {
    object,
    update: (dt, level, x, y, z) => {
      object.visible = level > 0.01;
      if (!object.visible) return;
      material.opacity = 0.5 * level;
      const fall = FALL_SPEED * dt;
      for (let i = 0; i < STREAKS; i++) {
        let h = offsets[i * 3 + 1] - fall;
        if (h < 0) h += HEIGHT;
        offsets[i * 3 + 1] = h;
        const px = x + offsets[i * 3];
        const py = y - 4 + h;
        const pz = z + offsets[i * 3 + 2];
        positions.set([px, py, pz, px + LEAN * STREAK_LENGTH, py + STREAK_LENGTH, pz], i * 6);
      }
      attribute.needsUpdate = true;
    },
  };
}
