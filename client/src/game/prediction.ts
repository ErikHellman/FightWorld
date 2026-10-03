export interface Vec2 {
  x: number;
  z: number;
}

// Mirrors crates/game/src/movement.rs. Keep the two in step.
export function sanitizeDir(x: number, z: number): Vec2 {
  const len = Math.hypot(x, z);
  if (!Number.isFinite(len) || len < 1e-4) return { x: 0, z: 0 };
  if (len > 1) return { x: x / len, z: z / len };
  return { x, z };
}

function clamp(v: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, v));
}

export function stepPosition(pos: Vec2, dirX: number, dirZ: number, speed: number, dt: number, halfSize: number): Vec2 {
  const d = sanitizeDir(dirX, dirZ);
  return {
    x: clamp(pos.x + d.x * speed * dt, -halfSize, halfSize),
    z: clamp(pos.z + d.z * speed * dt, -halfSize, halfSize),
  };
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
  private speed: number;
  private halfSize: number;
  private dt: number;

  constructor(speed: number, halfSize: number, dt: number, start: Vec2) {
    this.speed = speed;
    this.halfSize = halfSize;
    this.dt = dt;
    this.pos = start;
    this.prev = start;
  }

  /** Applies one fixed step locally and returns its sequence number. */
  applyLocal(moveX: number, moveZ: number): number {
    this.seq += 1;
    this.pending.push({ seq: this.seq, moveX, moveZ });
    this.prev = this.pos;
    this.pos = stepPosition(this.pos, moveX, moveZ, this.speed, this.dt, this.halfSize);
    return this.seq;
  }

  /** Rebases on the server position and replays inputs it has not processed yet. */
  reconcile(serverPos: Vec2, lastSeq: number): void {
    this.pending = this.pending.filter((p) => p.seq > lastSeq);
    let pos = serverPos;
    for (const p of this.pending) {
      pos = stepPosition(pos, p.moveX, p.moveZ, this.speed, this.dt, this.halfSize);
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
