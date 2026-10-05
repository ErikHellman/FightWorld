import * as THREE from "three";
import { PROJECTILE_CUES, type ShotLook } from "../feel/projectiles";
import type { Event } from "../protocol/Event";
import type { ProjectileKind } from "../protocol/ProjectileKind";
import type { Volley } from "../protocol/Volley";
import type { FxKit } from "./fx/kit";
import { fxTexture } from "./fx/textures";
import type { Ribbon } from "./fx/trails";
import { ADOPT_SECONDS, FADE_SECONDS, MUZZLE, ORPHAN_SECONDS, matchShot, volleyDirs } from "./ownShots";
import type { PropLibrary } from "./props";

/** Height above the ground at which shots fly. */
const SHOT_HEIGHT = 1.3;

/** Radians a shot spinning `spin` turns per second turns in `dt` seconds. */
export function spinStep(spin: number, dt: number): number {
  return spin * Math.PI * 2 * dt;
}

interface Flying {
  kind: ProjectileKind;
  /** Turned along the flight. */
  object: THREE.Group;
  /** The look inside it, which may spin. */
  body: THREE.Object3D;
  trail: Ribbon | null;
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
  travelled: number;
  age: number;
  /** Seconds of fading left, once it fades. */
  fading: number | null;
  dropped: boolean;
}

type ShotEvent = Extract<Event, { type: "Shot" }>;

/** Sets the opacity of everything drawn in `object`. */
function setOpacity(object: THREE.Object3D, opacity: number): void {
  object.traverse((node) => {
    const material = (node as Partial<THREE.Mesh>).material as THREE.Material | undefined;
    if (material) material.opacity = opacity;
  });
}

/** Projectiles and deployables: what combat adds to the scene besides characters and effects. */
export class Effects {
  private fx: FxKit;
  private scene: THREE.Scene;
  private heightAt: (x: number, z: number) => number;
  private props: PropLibrary;
  private shots = new Map<number, Flying>();
  private own: OwnShot[] = [];
  private deployed = new Map<number, THREE.Object3D>();
  private box = new THREE.BoxGeometry(1, 1, 1);

  constructor(fx: FxKit, scene: THREE.Scene, heightAt: (x: number, z: number) => number, props: PropLibrary) {
    this.fx = fx;
    this.scene = scene;
    this.heightAt = heightAt;
    this.props = props;
  }

  /** A `kind` of shot flying along (dirX, dirZ); `fadeable` ones get materials of their own. */
  private launch(kind: ProjectileKind, dirX: number, dirZ: number, fadeable: boolean) {
    const cue = PROJECTILE_CUES[kind];
    const body = this.look(cue.look, fadeable);
    const object = new THREE.Group();
    object.add(body);
    object.rotation.y = Math.atan2(dirX, dirZ);
    this.scene.add(object);
    const trail = cue.trail ? this.fx.trails.add(cue.trail.color, cue.trail.width, cue.trail.opacity) : null;
    return { kind, object, body, trail };
  }

  private look(look: ShotLook, fadeable: boolean): THREE.Object3D {
    if (look.type === "model") {
      const model = this.props.get(look.name);
      if (!model) return this.boxLook(0x8a5a2b, [0.08, 0.08, 1.1], fadeable);
      const copy = model.clone();
      copy.rotation.y = look.turn;
      if (fadeable) {
        copy.traverse((node) => {
          if (!(node instanceof THREE.Mesh)) return;
          const own = (node.material as THREE.Material).clone();
          own.transparent = true;
          own.userData.owned = true;
          node.material = own;
        });
      }
      return copy;
    }
    if (look.type === "glow") {
      const group = new THREE.Group();
      for (const [color, scale] of [
        [look.color, look.size * 2.2],
        [0xffffff, look.size * 0.7],
      ] as const) {
        const material = new THREE.SpriteMaterial({
          map: fxTexture("glow"),
          color,
          transparent: true,
          depthWrite: false,
          blending: THREE.AdditiveBlending,
        });
        material.userData.owned = true;
        const sprite = new THREE.Sprite(material);
        sprite.scale.setScalar(scale);
        group.add(sprite);
      }
      return group;
    }
    return this.boxLook(look.color, look.size, fadeable);
  }

  private boxLook(color: number, size: readonly [number, number, number], fadeable: boolean): THREE.Mesh {
    const material = new THREE.MeshLambertMaterial({ color, transparent: fadeable });
    material.userData.owned = true;
    const mesh = new THREE.Mesh(this.box, material);
    mesh.scale.set(...size);
    return mesh;
  }

  /** Takes a shot out of the scene; its trail fades on its own. */
  private end(shot: Flying): void {
    this.scene.remove(shot.object);
    shot.trail?.release();
    shot.object.traverse((node) => {
      const material = (node as Partial<THREE.Mesh>).material as THREE.Material | undefined;
      if (material?.userData.owned) material.dispose();
    });
  }

  /** Launches what a predicted move of the player fires, from (x, z) facing `facing`, before the server says so. */
  launchOwn(seq: number, volley: Volley, x: number, z: number, facing: number): void {
    const mx = x + Math.sin(facing) * MUZZLE;
    const mz = z + Math.cos(facing) * MUZZLE;
    const cue = PROJECTILE_CUES[volley.kind];
    if (cue.launch) this.fx.play(cue.launch, { x: mx, z: mz, facing });
    for (const dir of volleyDirs(facing, volley.count, volley.spread)) {
      const shot: OwnShot = {
        ...this.launch(volley.kind, dir.x, dir.z, true),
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
    setOpacity(shot.object, 1);
    shot.object.rotation.y = Math.atan2(event.dir_x, event.dir_z);
    this.shots.set(event.id, {
      kind: shot.kind,
      object: shot.object,
      body: shot.body,
      trail: shot.trail,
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
        const facing = Math.atan2(event.dir_x, event.dir_z);
        const launch = PROJECTILE_CUES[event.kind].launch;
        if (launch) this.fx.play(launch, { x: event.x, z: event.z, facing });
        const shot: Flying = {
          ...this.launch(event.kind, event.dir_x, event.dir_z, false),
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
        this.shots.delete(event.id);
        if (shot) this.end(shot);
        const cue = shot ? PROJECTILE_CUES[shot.kind] : null;
        const at = { x: event.x, z: event.z, facing: shot ? Math.atan2(shot.dirX, shot.dirZ) : 0, radius: event.burst };
        if (event.burst > 0) {
          if (cue?.burst) this.fx.play(cue.burst, at);
          else this.fx.fallback(at);
        } else if (cue) {
          this.fx.play(cue.impact, at);
        }
        break;
      }
      case "Deployed": {
        const object = event.kind === "Turret" ? this.turret() : this.trap();
        object.position.set(event.x, this.heightAt(event.x, event.z), event.z);
        this.scene.add(object);
        this.deployed.set(event.id, object);
        this.fx.play(event.kind === "Turret" ? "turret-pop" : "trap-set", { x: event.x, z: event.z, facing: 0 });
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

  private position(shot: Flying): void {
    const k = shot.blend / ADOPT_SECONDS;
    const x = shot.x + shot.offX * k;
    const z = shot.z + shot.offZ * k;
    shot.object.position.set(x, this.heightAt(x, z) + SHOT_HEIGHT, z);
    shot.trail?.push(shot.object.position);
  }

  /** Moves a shot along its path and spins it; returns how far it went. */
  private fly(shot: Flying, dt: number): number {
    const step = Math.min(shot.speed * dt, shot.left);
    shot.x += shot.dirX * step;
    shot.z += shot.dirZ * step;
    shot.left -= step;
    shot.blend = Math.max(0, shot.blend - dt);
    shot.body.rotation.x += spinStep(PROJECTILE_CUES[shot.kind].spin, dt);
    this.position(shot);
    return step;
  }

  update(dt: number): void {
    for (const [id, shot] of this.shots) {
      this.fly(shot, dt);
      // The server ends every shot; this only covers an end we never heard about.
      if (shot.left <= 0) {
        this.end(shot);
        this.shots.delete(id);
      }
    }
    this.own = this.own.filter((shot) => {
      shot.travelled += this.fly(shot, dt);
      shot.age += dt;
      if (shot.fading === null && shot.age >= ORPHAN_SECONDS) shot.fading = FADE_SECONDS;
      if (shot.fading !== null) {
        shot.fading -= dt;
        setOpacity(shot.object, Math.max(0, shot.fading / FADE_SECONDS));
      }
      const gone = shot.left <= 0 || (shot.fading !== null && shot.fading <= 0);
      if (gone) this.end(shot);
      return !gone;
    });
  }
}
