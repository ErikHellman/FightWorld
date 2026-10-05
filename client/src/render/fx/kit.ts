import * as THREE from "three";
import type { FxId } from "../../feel/fx";
import type { Area } from "../../protocol/Area";
import { type DecalStyle, Decals } from "./decals";
import { Flares } from "./flares";
import { DUST_PARTICLES, GLOW_PARTICLES, ParticleField } from "./particles";
import { FALLBACK, type Piece, RECIPES, type Range } from "./recipes";
import { Trails } from "./trails";

/** Where an effect plays: on the ground at (x, z), turned to `facing`, sized by the move's area or a radius. */
export interface EmitAt {
  x: number;
  z: number;
  facing: number;
  area?: Area | null;
  radius?: number;
}

/** A telegraph's mark on the ground, kept until its move goes off. */
export interface Mark {
  place(x: number, z: number, facing: number): void;
  fill(progress: number): void;
  flash(level: number): void;
  setOpacity(strength: number): void;
  remove(): void;
}

/** What the fight's effects need from the scene. */
export interface FxOutput {
  play(id: FxId, at: EmitAt): void;
  mark(area: Area, x: number, z: number, facing: number, style: DecalStyle): Mark;
}

/** A cone's half-width in radians. */
const CONE = 0.5;

const pick = (r: Range) => r[0] + Math.random() * (r[1] - r[0]);

/** How big an effect sized by its move is: the burst's radius, or the reach of its area. */
function areaRadius(at: EmitAt): number {
  if (at.radius !== undefined) return at.radius;
  const area = at.area;
  if (!area) return 1;
  return area.type === "Circle" ? area.radius : area.type === "Arc" ? area.range : area.length;
}

/** Every piece effects are made of, and the recipes that put them together. */
export class FxKit implements FxOutput {
  /** Seconds since the kit was made; particles are timed by it. */
  time = 0;
  readonly glow = new ParticleField(GLOW_PARTICLES, THREE.AdditiveBlending);
  readonly dust = new ParticleField(DUST_PARTICLES, THREE.NormalBlending);
  readonly decals: Decals;
  readonly flares: Flares;
  readonly trails: Trails;
  private heightAt: (x: number, z: number) => number;

  constructor(scene: THREE.Scene, heightAt: (x: number, z: number) => number) {
    this.heightAt = heightAt;
    this.decals = new Decals(scene, heightAt);
    this.flares = new Flares(scene);
    this.trails = new Trails(scene);
    scene.add(this.glow.points, this.dust.points);
  }

  play(id: FxId, at: EmitAt): void {
    for (const piece of RECIPES[id] ?? FALLBACK) this.piece(piece, at);
  }

  /** The shared ring, for something with no cue of its own. */
  fallback(at: EmitAt): void {
    for (const piece of FALLBACK) this.piece(piece, at);
  }

  mark(area: Area, x: number, z: number, facing: number, style: DecalStyle): Mark {
    return this.decals.add(area, x, z, facing, style);
  }

  update(dt: number, camera: THREE.PerspectiveCamera, viewportHeight: number): void {
    this.time += dt;
    const pixelsPerMetre = viewportHeight / (2 * Math.tan(THREE.MathUtils.degToRad(camera.fov) / 2));
    this.glow.update(this.time, pixelsPerMetre);
    this.dust.update(this.time, pixelsPerMetre);
    this.decals.update(dt);
    this.flares.update(dt);
    this.trails.update(dt, camera);
  }

  private piece(piece: Piece, at: EmitAt): void {
    const forward = piece.type === "particles" || piece.type === "sprite" ? piece.forward : 0;
    const ox = at.x + Math.sin(at.facing) * forward;
    const oz = at.z + Math.cos(at.facing) * forward;
    switch (piece.type) {
      case "particles": {
        const field = piece.field === "glow" ? this.glow : this.dust;
        const radius = piece.radius === "area" ? areaRadius(at) : piece.radius;
        for (let i = 0; i < piece.count; i++) {
          const a = piece.shape === "cone" ? at.facing + (Math.random() - 0.5) * 2 * CONE : Math.random() * Math.PI * 2;
          const r =
            piece.shape === "column" ? radius * Math.sqrt(Math.random()) : piece.shape === "ring" || piece.shape === "swirl" ? radius : 0;
          const x = ox + Math.sin(a) * r;
          const z = oz + Math.cos(a) * r;
          const speed = pick(piece.speed) * (piece.shape === "column" ? 0.2 : 1);
          // Out from the centre, or round it for a swirl.
          const dx = piece.shape === "swirl" ? Math.cos(a) : Math.sin(a);
          const dz = piece.shape === "swirl" ? -Math.sin(a) : Math.cos(a);
          field.spawn(
            {
              x,
              y: this.heightAt(x, z) + piece.height,
              z,
              vx: dx * speed,
              vy: pick(piece.up),
              vz: dz * speed,
              gravity: piece.gravity,
              life: pick(piece.life),
              size0: piece.size[0],
              size1: piece.size[1],
              color: piece.color,
              alpha: piece.alpha,
            },
            this.time,
          );
        }
        break;
      }
      case "sprite":
        for (let i = 0; i < piece.count; i++) {
          const x = ox + (Math.random() - 0.5) * 2 * piece.spread;
          const z = oz + (Math.random() - 0.5) * 2 * piece.spread;
          this.flares.sprite(piece, x, this.heightAt(x, z) + piece.height, z);
        }
        break;
      case "flash": {
        const area: Area =
          piece.shape === "area" && at.area
            ? at.area
            : { type: "Circle", radius: piece.radius === "area" ? areaRadius(at) : piece.radius };
        this.decals.add(area, at.x, at.z, at.facing, { color: piece.color, opacity: piece.opacity, outlineOnly: false }, piece.life).fill(1);
        break;
      }
      case "beam":
        this.flares.beam(piece.color, piece.radius, piece.height, piece.life, at.x, this.heightAt(at.x, at.z), at.z);
        break;
    }
  }
}
