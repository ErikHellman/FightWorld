import * as THREE from "three";
import type { Area } from "../../protocol/Area";
import { CappedList } from "./pool";

/** At most this many marks on the ground at once; a new one past it replaces the oldest. */
export const DECAL_CAP = 64;
/** Decals float this far above the ground so it never hides them. */
const LIFT = 0.05;

export interface DecalStyle {
  color: number;
  /** Opacity at full strength. */
  opacity: number;
  /** Only the outline, for the player's own telegraph. */
  outlineOnly: boolean;
}

/**
 * A flat mesh of `area` on y = 0, its maker at the origin facing +Z. Each vertex carries `fill`
 * (0 at the maker, 1 at the far edge) and `edge` (metres to the outline).
 */
export function decalGeometry(area: Area): THREE.BufferGeometry {
  const positions: number[] = [];
  const fill: number[] = [];
  const edge: number[] = [];
  let rows: number;
  let cols: number;
  if (area.type === "Line") {
    rows = 10;
    cols = 4;
    for (let i = 0; i <= rows; i++) {
      for (let j = 0; j <= cols; j++) {
        const z = (area.length * i) / rows;
        const x = -area.width / 2 + (area.width * j) / cols;
        positions.push(x, 0, z);
        fill.push(i / rows);
        edge.push(Math.min(area.width / 2 - Math.abs(x), area.length - z, z));
      }
    }
  } else {
    const radius = area.type === "Arc" ? area.range : area.radius;
    const half = area.type === "Arc" ? area.half_angle : Math.PI;
    rows = 8;
    cols = area.type === "Arc" ? 24 : 48;
    for (let i = 0; i <= rows; i++) {
      for (let j = 0; j <= cols; j++) {
        const r = (radius * i) / rows;
        const a = -half + (2 * half * j) / cols;
        positions.push(r * Math.sin(a), 0, r * Math.cos(a));
        fill.push(i / rows);
        // An arc's straight sides are outline too; a circle has none.
        const side = area.type === "Arc" ? r * Math.sin(Math.min(Math.PI / 2, half - Math.abs(a))) : Number.POSITIVE_INFINITY;
        edge.push(Math.min(radius - r, side));
      }
    }
  }
  const index: number[] = [];
  for (let i = 0; i < rows; i++) {
    for (let j = 0; j < cols; j++) {
      const a = i * (cols + 1) + j;
      const b = a + cols + 1;
      index.push(a, b, a + 1, a + 1, b, b + 1);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute("fill", new THREE.Float32BufferAttribute(fill, 1));
  geometry.setAttribute("edge", new THREE.Float32BufferAttribute(edge, 1));
  geometry.setIndex(index);
  return geometry;
}

const VERTEX = /* glsl */ `
attribute float fill;
attribute float edge;
varying float vFill;
varying float vEdge;
void main() {
  vFill = fill;
  vEdge = edge;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`;

// Fills from the far edge in toward the maker as uProgress goes 0 to 1; uFlash washes it white.
const FRAGMENT = /* glsl */ `
uniform vec3 uColor;
uniform float uProgress;
uniform float uOpacity;
uniform float uFlash;
uniform float uOutlineOnly;
varying float vFill;
varying float vEdge;
void main() {
  float outline = 1.0 - smoothstep(0.05, 0.12, vEdge);
  float filled = step(1.0 - uProgress, vFill) * (1.0 - uOutlineOnly);
  float wash = 0.12 * (1.0 - uOutlineOnly);
  float alpha = max(outline * 0.9, filled * 0.45 + wash);
  vec3 color = mix(uColor, vec3(1.0), uFlash * 0.7);
  gl_FragColor = vec4(color, min(1.0, alpha + uFlash * 0.4) * uOpacity);
}`;

type Uniforms = {
  uColor: { value: THREE.Color };
  uProgress: { value: number };
  uOpacity: { value: number };
  uFlash: { value: number };
  uOutlineOnly: { value: number };
};

/** One mark on the ground, draped over the terrain wherever it is placed. */
export class Decal {
  readonly mesh: THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial & { uniforms: Uniforms }>;
  /** Seconds it lasts, fading out; Infinity while its owner decides. */
  readonly life: number;
  age = 0;
  /** Taken off the ground: removed by its owner or pushed out of a full pool. */
  gone = false;
  private opacity: number;
  private flat: Float32Array;
  private heightAt: (x: number, z: number) => number;

  constructor(area: Area, style: DecalStyle, life: number, heightAt: (x: number, z: number) => number) {
    const geometry = decalGeometry(area);
    const pos = geometry.getAttribute("position");
    this.flat = new Float32Array(pos.count * 2);
    for (let i = 0; i < pos.count; i++) {
      this.flat[i * 2] = pos.getX(i);
      this.flat[i * 2 + 1] = pos.getZ(i);
    }
    const uniforms: Uniforms = {
      uColor: { value: new THREE.Color(style.color) },
      uProgress: { value: 0 },
      uOpacity: { value: style.opacity },
      uFlash: { value: 0 },
      uOutlineOnly: { value: style.outlineOnly ? 1 : 0 },
    };
    const material = new THREE.ShaderMaterial({
      uniforms,
      vertexShader: VERTEX,
      fragmentShader: FRAGMENT,
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
      polygonOffset: true,
      polygonOffsetFactor: -1,
      polygonOffsetUnits: -4,
    }) as THREE.ShaderMaterial & { uniforms: Uniforms };
    this.mesh = new THREE.Mesh(geometry, material);
    this.life = life;
    this.opacity = style.opacity;
    this.heightAt = heightAt;
  }

  /** Puts the mark at (x, z) turned to `facing`, and lays it over the ground there. */
  place(x: number, z: number, facing: number): void {
    const ground = this.heightAt(x, z);
    this.mesh.position.set(x, ground, z);
    this.mesh.rotation.y = facing;
    const cos = Math.cos(facing);
    const sin = Math.sin(facing);
    const pos = this.mesh.geometry.getAttribute("position");
    for (let i = 0; i < pos.count; i++) {
      const lx = this.flat[i * 2]!;
      const lz = this.flat[i * 2 + 1]!;
      pos.setY(i, this.heightAt(x + lx * cos + lz * sin, z - lx * sin + lz * cos) - ground + LIFT);
    }
    pos.needsUpdate = true;
  }

  fill(progress: number): void {
    this.mesh.material.uniforms.uProgress.value = progress;
  }

  flash(level: number): void {
    this.mesh.material.uniforms.uFlash.value = level;
  }

  /** Strength from 0 to 1 of the style's opacity. */
  setOpacity(strength: number): void {
    this.mesh.material.uniforms.uOpacity.value = this.opacity * strength;
  }

  remove(): void {
    this.gone = true;
  }
}

/** Every mark on the ground, at most `capacity` of them. */
export class Decals {
  private list: CappedList<Decal>;
  private scene: THREE.Scene;
  private heightAt: (x: number, z: number) => number;

  constructor(scene: THREE.Scene, heightAt: (x: number, z: number) => number, capacity = DECAL_CAP) {
    this.scene = scene;
    this.heightAt = heightAt;
    this.list = new CappedList(capacity, (d) => {
      d.gone = true;
      scene.remove(d.mesh);
      d.mesh.geometry.dispose();
      d.mesh.material.dispose();
    });
  }

  add(area: Area, x: number, z: number, facing: number, style: DecalStyle, life = Number.POSITIVE_INFINITY): Decal {
    const decal = new Decal(area, style, life, this.heightAt);
    decal.place(x, z, facing);
    this.scene.add(decal.mesh);
    this.list.add(decal);
    return decal;
  }

  get count(): number {
    return this.list.items.length;
  }

  update(dt: number): void {
    for (const d of this.list.items) {
      if (!Number.isFinite(d.life)) continue;
      d.age += dt;
      d.setOpacity(Math.max(0, 1 - d.age / d.life));
    }
    this.list.retain((d) => !d.gone && d.age < d.life);
  }
}
