import type { WorldData } from "../protocol/WorldData";
import { distToCreeks } from "../world/math";

export interface Vec2 {
  x: number;
  z: number;
}

export interface Circle {
  x: number;
  z: number;
  r: number;
}

/** What movement needs to know about the world. */
export interface MoveEnv {
  radius: number;
  playerRadius: number;
  colliders: Circle[];
  creeks: [number, number][][];
  wadeHalfWidth: number;
  wadeSpeedFactor: number;
}

export function moveEnvFromWorld(world: WorldData): MoveEnv {
  const colliders: Circle[] = [];
  for (const p of world.placements) {
    // The forest wall is beyond the world edge; the edge clamp already keeps players out.
    if (p.collider > 0 && Math.hypot(p.x, p.z) < world.radius + p.collider + world.player_radius) {
      colliders.push({ x: p.x, z: p.z, r: p.collider });
    }
  }
  return {
    radius: world.radius,
    playerRadius: world.player_radius,
    colliders,
    creeks: world.creeks,
    wadeHalfWidth: world.wade_half_width,
    wadeSpeedFactor: world.wade_speed_factor,
  };
}

// The functions below mirror crates/game/src/movement.rs, collision.rs and map.rs. Keep them in step.

export function sanitizeDir(x: number, z: number): Vec2 {
  const len = Math.hypot(x, z);
  if (!Number.isFinite(len) || len < 1e-4) return { x: 0, z: 0 };
  if (len > 1) return { x: x / len, z: z / len };
  return { x, z };
}

function resolve(colliders: Circle[], x: number, z: number, r: number): Vec2 {
  for (let pass = 0; pass < 2; pass++) {
    for (const c of colliders) {
      const dx = x - c.x;
      const dz = z - c.z;
      const min = c.r + r;
      const d = Math.hypot(dx, dz);
      if (d >= min) continue;
      if (d < 1e-5) {
        x = c.x + min;
      } else {
        x = c.x + (dx / d) * min;
        z = c.z + (dz / d) * min;
      }
    }
  }
  return { x, z };
}

export function stepPosition(env: MoveEnv, pos: Vec2, dirX: number, dirZ: number, speed: number, dt: number): Vec2 {
  const d = sanitizeDir(dirX, dirZ);
  const wading = distToCreeks(env.creeks, pos.x, pos.z) < env.wadeHalfWidth;
  const v = wading ? speed * env.wadeSpeedFactor : speed;
  const p = resolve(env.colliders, pos.x + d.x * v * dt, pos.z + d.z * v * dt, env.playerRadius);
  const distance = Math.hypot(p.x, p.z);
  if (distance > env.radius) return { x: (p.x / distance) * env.radius, z: (p.z / distance) * env.radius };
  return p;
}

interface PendingInput {
  seq: number;
  moveX: number;
  moveZ: number;
}

export class Predictor {
  pos: Vec2;
  private prev: Vec2;
  private pending: PendingInput[] = [];
  private seq = 0;
  private env: MoveEnv;
  private speed: number;
  private dt: number;

  constructor(env: MoveEnv, speed: number, dt: number, start: Vec2) {
    this.env = env;
    this.speed = speed;
    this.dt = dt;
    this.pos = start;
    this.prev = start;
  }

  /** Applies one fixed step locally and returns its sequence number. */
  applyLocal(moveX: number, moveZ: number): number {
    this.seq += 1;
    this.pending.push({ seq: this.seq, moveX, moveZ });
    this.prev = this.pos;
    this.pos = stepPosition(this.env, this.pos, moveX, moveZ, this.speed, this.dt);
    return this.seq;
  }

  /** Rebases on the server position and replays inputs it has not processed yet. */
  reconcile(serverPos: Vec2, lastSeq: number): void {
    this.pending = this.pending.filter((p) => p.seq > lastSeq);
    let pos = serverPos;
    for (const p of this.pending) {
      pos = stepPosition(this.env, pos, p.moveX, p.moveZ, this.speed, this.dt);
    }
    this.pos = pos;
  }

  renderPos(alpha: number): Vec2 {
    return {
      x: this.prev.x + (this.pos.x - this.prev.x) * alpha,
      z: this.prev.z + (this.pos.z - this.prev.z) * alpha,
    };
  }
}
