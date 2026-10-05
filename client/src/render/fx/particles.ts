import * as THREE from "three";

/** At most this many particles glow (added light) and this many drift as dust or smoke: 2,000 together. */
export const GLOW_PARTICLES = 1000;
export const DUST_PARTICLES = 1000;

export interface Particle {
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
  /** Downward pull in m/s²; negative floats up. */
  gravity: number;
  /** Seconds it lives. */
  life: number;
  /** Size in metres at birth and at death. */
  size0: number;
  size1: number;
  color: number;
  /** Opacity at birth; it fades to nothing over its life. */
  alpha: number;
}

/** Where a particle is `age` seconds after its birth: what the vertex shader draws. */
export function particleAt(p: Particle, age: number): { x: number; y: number; z: number } {
  return { x: p.x + p.vx * age, y: p.y + p.vy * age - 0.5 * p.gravity * age * age, z: p.z + p.vz * age };
}

const VERTEX = /* glsl */ `
uniform float uTime;
uniform float uPixels;
attribute vec3 velocity;
attribute vec4 timing; // born, life, gravity, alpha
attribute vec2 sizes;
attribute vec3 tint;
varying vec3 vColor;
varying float vAlpha;
void main() {
  float age = uTime - timing.x;
  float k = age / timing.y;
  if (age < 0.0 || k >= 1.0) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    gl_PointSize = 0.0;
    vAlpha = 0.0;
    return;
  }
  vec3 p = position + velocity * age + vec3(0.0, -0.5 * timing.z * age * age, 0.0);
  vec4 mv = modelViewMatrix * vec4(p, 1.0);
  gl_Position = projectionMatrix * mv;
  gl_PointSize = mix(sizes.x, sizes.y, k) * uPixels / max(0.1, -mv.z);
  vColor = tint;
  vAlpha = timing.w * (1.0 - k);
}`;

const FRAGMENT = /* glsl */ `
varying vec3 vColor;
varying float vAlpha;
void main() {
  float r = length(gl_PointCoord - 0.5) * 2.0;
  if (r > 1.0) discard;
  gl_FragColor = vec4(vColor, vAlpha * (1.0 - r * r));
}`;

/**
 * Particles moved by the GPU: each slot holds where and when a particle was born and how it
 * moves, and the vertex shader works out where it is now. A full field reuses its oldest slot.
 */
export class ParticleField {
  readonly points: THREE.Points;
  readonly capacity: number;
  private next = 0;
  private dirty = false;
  private position: THREE.BufferAttribute;
  private velocity: THREE.BufferAttribute;
  private timing: THREE.BufferAttribute;
  private sizes: THREE.BufferAttribute;
  private tint: THREE.BufferAttribute;
  private uniforms = { uTime: { value: 0 }, uPixels: { value: 800 } };
  private color = new THREE.Color();

  constructor(capacity: number, blending: THREE.Blending) {
    this.capacity = capacity;
    const geometry = new THREE.BufferGeometry();
    const attribute = (name: string, size: number) => {
      const a = new THREE.BufferAttribute(new Float32Array(capacity * size), size);
      a.setUsage(THREE.DynamicDrawUsage);
      geometry.setAttribute(name, a);
      return a;
    };
    this.position = attribute("position", 3);
    this.velocity = attribute("velocity", 3);
    this.timing = attribute("timing", 4);
    this.sizes = attribute("sizes", 2);
    this.tint = attribute("tint", 3);
    // Every slot starts long dead.
    for (let i = 0; i < capacity; i++) this.timing.setXYZW(i, -1e9, 1, 0, 0);
    const material = new THREE.ShaderMaterial({
      uniforms: this.uniforms,
      vertexShader: VERTEX,
      fragmentShader: FRAGMENT,
      transparent: true,
      depthWrite: false,
      blending,
    });
    this.points = new THREE.Points(geometry, material);
    // The shader moves the particles; the geometry's bounds mean nothing.
    this.points.frustumCulled = false;
  }

  spawn(p: Particle, time: number): void {
    const i = this.next;
    this.next = (this.next + 1) % this.capacity;
    this.color.setHex(p.color);
    this.position.setXYZ(i, p.x, p.y, p.z);
    this.velocity.setXYZ(i, p.vx, p.vy, p.vz);
    this.timing.setXYZW(i, time, p.life, p.gravity, p.alpha);
    this.sizes.setXY(i, p.size0, p.size1);
    this.tint.setXYZ(i, this.color.r, this.color.g, this.color.b);
    this.dirty = true;
  }

  /** How many particles are still alive at `time`. */
  alive(time: number): number {
    let n = 0;
    for (let i = 0; i < this.capacity; i++) {
      const age = time - this.timing.getX(i);
      if (age >= 0 && age < this.timing.getY(i)) n += 1;
    }
    return n;
  }

  update(time: number, pixelsPerMetre: number): void {
    this.uniforms.uTime.value = time;
    this.uniforms.uPixels.value = pixelsPerMetre;
    if (!this.dirty) return;
    for (const a of [this.position, this.velocity, this.timing, this.sizes, this.tint]) a.needsUpdate = true;
    this.dirty = false;
  }
}
