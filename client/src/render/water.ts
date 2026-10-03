import * as THREE from "three";
import type { WorldData } from "../protocol/WorldData";
import type { Heightfield } from "../world/heightfield";

const VERTEX = `
varying vec2 vUv;
void main() {
  vUv = uv;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`;

const FRAGMENT = `
uniform float uTime;
uniform float uLight;
varying vec2 vUv;
void main() {
  float ripple = sin(vUv.y * 5.0 - uTime * 2.0 + sin(vUv.x * 6.2832) * 1.5) * 0.5 + 0.5;
  float bank = smoothstep(0.0, 0.25, 1.0 - abs(vUv.x - 0.5) * 2.0);
  vec3 color = mix(vec3(0.22, 0.58, 0.82), vec3(0.62, 0.88, 0.96), ripple * 0.35);
  gl_FragColor = vec4(color * uLight, 0.82 * bank);
  #include <colorspace_fragment>
}`;

export interface Water {
  mesh: THREE.Mesh;
  update(timeSeconds: number): void;
  /** The shader is unlit, so the sky tells it how bright the day is: 1 at noon. */
  setLight(light: number): void;
}

/** A flat ribbon of water along each creek, sitting just above the bed. */
export function buildWater(hf: Heightfield, world: WorldData): Water {
  const positions: number[] = [];
  const uvs: number[] = [];
  const indices: number[] = [];
  const w = world.water_half_width;

  for (const creek of world.creeks) {
    const base = positions.length / 3;
    for (let i = 0; i < creek.length; i++) {
      const [x, z] = creek[i];
      const [ax, az] = creek[Math.max(0, i - 1)];
      const [bx, bz] = creek[Math.min(creek.length - 1, i + 1)];
      const len = Math.hypot(bx - ax, bz - az) || 1;
      const nx = -(bz - az) / len;
      const nz = (bx - ax) / len;
      const y = hf.heightAt(x, z) + world.water_above_bed;
      positions.push(x + nx * w, y, z + nz * w, x - nx * w, y, z - nz * w);
      uvs.push(0, i, 1, i);
      if (i > 0) {
        const a = base + (i - 1) * 2;
        indices.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
      }
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute("uv", new THREE.Float32BufferAttribute(uvs, 2));
  geometry.setIndex(indices);
  const uniforms = { uTime: { value: 0 }, uLight: { value: 1 } };
  const material = new THREE.ShaderMaterial({
    uniforms,
    vertexShader: VERTEX,
    fragmentShader: FRAGMENT,
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
  });
  return {
    mesh: new THREE.Mesh(geometry, material),
    update: (timeSeconds) => {
      uniforms.uTime.value = timeSeconds;
    },
    setLight: (light) => {
      uniforms.uLight.value = light;
    },
  };
}
