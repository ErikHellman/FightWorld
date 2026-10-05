import * as THREE from "three";

/** Positions a ribbon remembers. */
const POINTS = 12;
/** Seconds a ribbon whose projectile has ended takes to fade. */
const FADE = 0.25;

/** A ribbon drawn through a projectile's recent positions, turned to face the camera. */
export class Ribbon {
  readonly mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  /** Seconds of fading left once released; null while its shot flies. */
  fading: number | null = null;
  private points: THREE.Vector3[] = [];
  private position: THREE.BufferAttribute;
  private color: THREE.BufferAttribute;
  private width: number;
  private opacity: number;
  private rgb: THREE.Color;
  private tangent = new THREE.Vector3();
  private toEye = new THREE.Vector3();
  private side = new THREE.Vector3();

  constructor(color: number, width: number, opacity: number) {
    this.width = width;
    this.opacity = opacity;
    this.rgb = new THREE.Color(color);
    const geometry = new THREE.BufferGeometry();
    this.position = new THREE.BufferAttribute(new Float32Array(POINTS * 2 * 3), 3);
    this.color = new THREE.BufferAttribute(new Float32Array(POINTS * 2 * 4), 4);
    this.position.setUsage(THREE.DynamicDrawUsage);
    this.color.setUsage(THREE.DynamicDrawUsage);
    geometry.setAttribute("position", this.position);
    geometry.setAttribute("color", this.color);
    const index: number[] = [];
    for (let i = 0; i < POINTS - 1; i++) {
      const a = i * 2;
      index.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
    }
    geometry.setIndex(index);
    geometry.setDrawRange(0, 0);
    const material = new THREE.MeshBasicMaterial({
      vertexColors: true,
      transparent: true,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
    });
    this.mesh = new THREE.Mesh(geometry, material);
    this.mesh.frustumCulled = false;
  }

  /** The projectile's newest position. */
  push(p: THREE.Vector3): void {
    if (this.fading !== null) return;
    this.points.unshift(p.clone());
    if (this.points.length > POINTS) this.points.pop();
  }

  /** Its projectile ended: fade out. */
  release(): void {
    this.fading ??= FADE;
  }

  /** Rebuilds the ribbon to face `eye`; false once it has faded away. */
  update(dt: number, eye: THREE.Vector3): boolean {
    if (this.fading !== null) {
      this.fading -= dt;
      if (this.fading <= 0) return false;
    }
    const fade = this.fading === null ? 1 : this.fading / FADE;
    const n = this.points.length;
    for (let i = 0; i < n; i++) {
      const p = this.points[i]!;
      this.tangent.subVectors(this.points[Math.max(0, i - 1)]!, this.points[Math.min(n - 1, i + 1)]!);
      this.toEye.subVectors(eye, p);
      // 1 at the head, 0 at the tail: the ribbon narrows and fades behind the shot.
      const k = n > 1 ? 1 - i / (n - 1) : 1;
      this.side.crossVectors(this.tangent, this.toEye).normalize().multiplyScalar((this.width / 2) * (0.3 + 0.7 * k));
      this.position.setXYZ(i * 2, p.x + this.side.x, p.y + this.side.y, p.z + this.side.z);
      this.position.setXYZ(i * 2 + 1, p.x - this.side.x, p.y - this.side.y, p.z - this.side.z);
      const alpha = this.opacity * k * fade;
      this.color.setXYZW(i * 2, this.rgb.r, this.rgb.g, this.rgb.b, alpha);
      this.color.setXYZW(i * 2 + 1, this.rgb.r, this.rgb.g, this.rgb.b, alpha);
    }
    this.position.needsUpdate = true;
    this.color.needsUpdate = true;
    this.mesh.geometry.setDrawRange(0, Math.max(0, n - 1) * 6);
    return true;
  }

  dispose(): void {
    this.mesh.geometry.dispose();
    this.mesh.material.dispose();
  }
}

/** Every ribbon in the scene. */
export class Trails {
  private scene: THREE.Scene;
  private list: Ribbon[] = [];

  constructor(scene: THREE.Scene) {
    this.scene = scene;
  }

  add(color: number, width: number, opacity: number): Ribbon {
    const ribbon = new Ribbon(color, width, opacity);
    this.scene.add(ribbon.mesh);
    this.list.push(ribbon);
    return ribbon;
  }

  get count(): number {
    return this.list.length;
  }

  update(dt: number, camera: THREE.Camera): void {
    this.list = this.list.filter((ribbon) => {
      if (ribbon.update(dt, camera.position)) return true;
      this.scene.remove(ribbon.mesh);
      ribbon.dispose();
      return false;
    });
  }
}
