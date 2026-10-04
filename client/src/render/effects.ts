import * as THREE from "three";
import type { Event } from "../protocol/Event";
import type { ProjectileKind } from "../protocol/ProjectileKind";
import type { Volley } from "../protocol/Volley";
import { ADOPT_SECONDS, FADE_SECONDS, MUZZLE, ORPHAN_SECONDS, matchShot, volleyDirs } from "./ownShots";
import type { PropLibrary } from "./props";

/** Height above the ground at which shots fly. */
const SHOT_HEIGHT = 1.3;
const BURST_SECONDS = 0.35;

interface Look {
  color: number;
  /** Width, height, length. */
  size: [number, number, number];
  glow?: boolean;
}

const LOOKS: Record<ProjectileKind, Look> = {
  Arrow: { color: 0x8a5a2b, size: [0.08, 0.08, 1.1] },
  Pellet: { color: 0x444444, size: [0.14, 0.14, 0.14] },
  Bolt: { color: 0x9b6bff, size: [0.35, 0.35, 0.6], glow: true },
  Fireball: { color: 0xff7a1a, size: [0.7, 0.7, 0.7], glow: true },
  Thorn: { color: 0x4f9a3a, size: [0.12, 0.12, 0.7] },
  Knife: { color: 0xcfd6dd, size: [0.06, 0.2, 0.5] },
  Bomb: { color: 0x2b2b2b, size: [0.5, 0.5, 0.5] },
  Roots: { color: 0x7a5230, size: [0.45, 0.45, 0.45] },
  TurretShot: { color: 0xffd166, size: [0.16, 0.16, 0.5], glow: true },
};

interface Flying {
  mesh: THREE.Mesh;
  x: number;
  z: number;
  dirX: number;
  dirZ: number;
  speed: number;
  left: number;
  /** Drawn this far off its path, easing away over `blend` seconds after a predicted shot is claimed. */
  offX: number;
  offZ: number;
  blend: number;
}

/** A projectile launched for the player's predicted move, waiting for the server's. */
interface OwnShot extends Flying {
  seq: number;
  kind: ProjectileKind;
  travelled: number;
  age: number;
  /** Seconds of fading left, once it fades. */
  fading: number | null;
  dropped: boolean;
}

type ShotEvent = Extract<Event, { type: "Shot" }>;

interface Ring {
  mesh: THREE.Mesh;
  age: number;
  radius: number;
}

/** Projectiles, bursts and deployables: everything combat adds to the scene besides characters. */
export class Effects {
  private scene: THREE.Scene;
  private heightAt: (x: number, z: number) => number;
  private props: PropLibrary;
  private shots = new Map<number, Flying>();
  private own: OwnShot[] = [];
  private rings: Ring[] = [];
  private deployed = new Map<number, THREE.Object3D>();
  private box = new THREE.BoxGeometry(1, 1, 1);
  private ring = new THREE.RingGeometry(0.82, 1, 40).rotateX(-Math.PI / 2);

  constructor(scene: THREE.Scene, heightAt: (x: number, z: number) => number, props: PropLibrary) {
    this.scene = scene;
    this.heightAt = heightAt;
    this.props = props;
  }

  private shotMesh(kind: ProjectileKind, dirX: number, dirZ: number, fadeable: boolean): THREE.Mesh {
    const look = LOOKS[kind];
    const material = look.glow
      ? new THREE.MeshBasicMaterial({ color: look.color, transparent: fadeable })
      : new THREE.MeshLambertMaterial({ color: look.color, transparent: fadeable });
    const mesh = new THREE.Mesh(this.box, material);
    mesh.scale.set(...look.size);
    mesh.rotation.y = Math.atan2(dirX, dirZ);
    this.scene.add(mesh);
    return mesh;
  }

  /** Launches what a predicted move of the player fires, from (x, z) facing `facing`, before the server says so. */
  launchOwn(seq: number, volley: Volley, x: number, z: number, facing: number): void {
    const mx = x + Math.sin(facing) * MUZZLE;
    const mz = z + Math.cos(facing) * MUZZLE;
    for (const dir of volleyDirs(facing, volley.count, volley.spread)) {
      const shot: OwnShot = {
        mesh: this.shotMesh(volley.kind, dir.x, dir.z, true),
        x: mx,
        z: mz,
        dirX: dir.x,
        dirZ: dir.z,
        speed: volley.speed,
        left: volley.range,
        offX: 0,
        offZ: 0,
        blend: 0,
        seq,
        kind: volley.kind,
        travelled: 0,
        age: 0,
        fading: null,
        dropped: false,
      };
      this.own.push(shot);
      this.position(shot);
    }
  }

  /** The server refused the move: its shots fade instead of waiting to be claimed. */
  dropOwn(seq: number): void {
    for (const shot of this.own) {
      if (shot.seq !== seq) continue;
      shot.dropped = true;
      shot.fading ??= FADE_SECONDS;
    }
  }

  /** The server's shot takes over a predicted one: its id and path, keeping how far it has flown. */
  private adopt(i: number, event: ShotEvent): void {
    const [shot] = this.own.splice(i, 1);
    if (!shot) return;
    const travelled = Math.min(shot.travelled, event.range);
    const x = event.x + event.dir_x * travelled;
    const z = event.z + event.dir_z * travelled;
    (shot.mesh.material as THREE.Material).opacity = 1;
    shot.mesh.rotation.y = Math.atan2(event.dir_x, event.dir_z);
    this.shots.set(event.id, {
      mesh: shot.mesh,
      x,
      z,
      dirX: event.dir_x,
      dirZ: event.dir_z,
      speed: event.speed,
      left: event.range - travelled,
      offX: shot.x - x,
      offZ: shot.z - z,
      blend: ADOPT_SECONDS,
    });
  }

  handle(event: Event, me: number): void {
    switch (event.type) {
      case "Shot": {
        const claimed = event.owner === me ? matchShot(this.own, event.kind, event.dir_x, event.dir_z) : -1;
        if (claimed >= 0) {
          this.adopt(claimed, event);
          break;
        }
        const shot: Flying = {
          mesh: this.shotMesh(event.kind, event.dir_x, event.dir_z, false),
          x: event.x,
          z: event.z,
          dirX: event.dir_x,
          dirZ: event.dir_z,
          speed: event.speed,
          left: event.range,
          offX: 0,
          offZ: 0,
          blend: 0,
        };
        this.shots.set(event.id, shot);
        this.position(shot);
        break;
      }
      case "ShotEnded": {
        const shot = this.shots.get(event.id);
        if (shot) this.scene.remove(shot.mesh);
        this.shots.delete(event.id);
        if (event.burst > 0) this.burst(event.x, event.z, event.burst);
        break;
      }
      case "Burst":
        this.burst(event.x, event.z, event.radius);
        break;
      case "Deployed": {
        const object = event.kind === "Turret" ? this.turret() : this.trap();
        object.position.set(event.x, this.heightAt(event.x, event.z), event.z);
        this.scene.add(object);
        this.deployed.set(event.id, object);
        break;
      }
      case "Undeployed": {
        const object = this.deployed.get(event.id);
        if (object) this.scene.remove(object);
        this.deployed.delete(event.id);
        break;
      }
    }
  }

  private turret(): THREE.Object3D {
    const model = this.props.get("turret_base");
    if (model) return model.clone();
    return new THREE.Mesh(new THREE.CylinderGeometry(0.5, 0.7, 1.2, 8), new THREE.MeshLambertMaterial({ color: 0x8a8f98 }));
  }

  private trap(): THREE.Object3D {
    const mesh = new THREE.Mesh(
      new THREE.CylinderGeometry(0.9, 0.9, 0.12, 16),
      new THREE.MeshLambertMaterial({ color: 0x6b4a2b }),
    );
    mesh.position.y = 0.06;
    const group = new THREE.Group();
    group.add(mesh);
    return group;
  }

  private burst(x: number, z: number, radius: number): void {
    const material = new THREE.MeshBasicMaterial({ color: 0xfff2b0, transparent: true, depthWrite: false });
    const mesh = new THREE.Mesh(this.ring, material);
    mesh.position.set(x, this.heightAt(x, z) + 0.25, z);
    this.scene.add(mesh);
    this.rings.push({ mesh, age: 0, radius });
  }

  private position(shot: Flying): void {
    const k = shot.blend / ADOPT_SECONDS;
    const x = shot.x + shot.offX * k;
    const z = shot.z + shot.offZ * k;
    shot.mesh.position.set(x, this.heightAt(x, z) + SHOT_HEIGHT, z);
  }

  /** Moves a shot along its path; returns how far. */
  private fly(shot: Flying, dt: number): number {
    const step = Math.min(shot.speed * dt, shot.left);
    shot.x += shot.dirX * step;
    shot.z += shot.dirZ * step;
    shot.left -= step;
    shot.blend = Math.max(0, shot.blend - dt);
    this.position(shot);
    return step;
  }

  update(dt: number): void {
    for (const [id, shot] of this.shots) {
      this.fly(shot, dt);
      // The server ends every shot; this only covers an end we never heard about.
      if (shot.left <= 0) {
        this.scene.remove(shot.mesh);
        this.shots.delete(id);
      }
    }
    this.own = this.own.filter((shot) => {
      shot.travelled += this.fly(shot, dt);
      shot.age += dt;
      if (shot.fading === null && shot.age >= ORPHAN_SECONDS) shot.fading = FADE_SECONDS;
      if (shot.fading !== null) {
        shot.fading -= dt;
        (shot.mesh.material as THREE.Material).opacity = Math.max(0, shot.fading / FADE_SECONDS);
      }
      const gone = shot.left <= 0 || (shot.fading !== null && shot.fading <= 0);
      if (gone) this.scene.remove(shot.mesh);
      return !gone;
    });
    this.rings = this.rings.filter((ring) => {
      ring.age += dt;
      const t = Math.min(1, ring.age / BURST_SECONDS);
      ring.mesh.scale.setScalar(ring.radius * (0.3 + 0.7 * t));
      (ring.mesh.material as THREE.MeshBasicMaterial).opacity = 1 - t;
      if (t < 1) return true;
      this.scene.remove(ring.mesh);
      return false;
    });
  }
}
