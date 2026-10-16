import type { Bridge } from "../protocol/Bridge";
import type { CryptData } from "../protocol/CryptData";
import type { Motion } from "../protocol/Motion";
import type { SkillInfo } from "../protocol/SkillInfo";
import type { TavernData } from "../protocol/TavernData";
import type { WorldData } from "../protocol/WorldData";
import { keepOffSides, onBridge } from "../world/bridges";
import { cryptExit, cryptRoom, keepInCrypt } from "../world/crypt";
import { distToCreeks } from "../world/math";
import { inRoom, keepInside, passage } from "../world/tavern";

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
  tavern: TavernData;
  crypt: CryptData;
  bridges: Bridge[];
}

export function moveEnvFromWorld(world: WorldData): MoveEnv {
  // Every solid placement, in placement order: the server resolves collisions in that order,
  // and it also collides with the forest wall just beyond the world edge.
  const colliders: Circle[] = [];
  for (const p of world.placements) {
    if (p.collider > 0) colliders.push({ x: p.x, z: p.z, r: p.collider });
  }
  return {
    radius: world.radius,
    playerRadius: world.player_radius,
    colliders,
    creeks: world.creeks,
    wadeHalfWidth: world.wade_half_width,
    wadeSpeedFactor: world.wade_speed_factor,
    tavern: world.tavern,
    crypt: world.crypt,
    bridges: world.bridges,
  };
}

// The functions below mirror crates/game/src/movement.rs, collision.rs and map.rs. Keep them in step.

export function sanitizeDir(x: number, z: number): Vec2 {
  const len = Math.hypot(x, z);
  if (!Number.isFinite(len) || len < 1e-4) return { x: 0, z: 0 };
  if (len > 1) return { x: x / len, z: z / len };
  return { x, z };
}

export function resolve(colliders: Circle[], x: number, z: number, r: number): Vec2 {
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
  const wading = distToCreeks(env.creeks, pos.x, pos.z) < env.wadeHalfWidth && !onBridge(env.bridges, pos.x, pos.z);
  const v = wading ? speed * env.wadeSpeedFactor : speed;
  const hit = resolve(env.colliders, pos.x + d.x * v * dt, pos.z + d.z * v * dt, env.playerRadius);
  const p = keepOffSides(env.bridges, pos.x, pos.z, hit.x, hit.z, env.playerRadius);
  if (inRoom(env.tavern, pos.x, pos.z)) return keepInside(env.tavern, p.x, p.z, env.playerRadius);
  const room = cryptRoom(env.crypt, pos.x, pos.z);
  if (room !== null) return keepInCrypt(env.crypt, room, p.x, p.z, env.playerRadius);
  const distance = Math.hypot(p.x, p.z);
  if (distance > env.radius) return { x: (p.x / distance) * env.radius, z: (p.z / distance) * env.radius };
  return p;
}

/** What the client needs of a kit move to predict it. */
export interface MoveDef {
  windup: number;
  lock: number;
  lockMove: number;
  motion: Motion | null;
}

export function moveDef(skill: SkillInfo): MoveDef {
  return { windup: skill.windup, lock: skill.lock, lockMove: skill.lock_move, motion: skill.motion };
}

/** A press the client expects the server to start, now or once the current move ends. */
export interface Press {
  /** The input that carried it. */
  seq: number;
  /** As in `SelfState.cooldowns`: 0 attack, 1-3 skills, 4 dodge. */
  slot: number;
  /** That input's walking direction; a dodge rolls this way. */
  moveX: number;
  moveZ: number;
  def: MoveDef;
}

export const SLOT_ATTACK = 0;
export const SLOT_DODGE = 4;
/** ACTION_BUFFER_SECONDS in crates/game/src/world/mod.rs. */
export const BUFFER_SECONDS = 0.3;

/** The player's own move as the server runs it: Fighter's lock, pending wind-up, dash and buffered press. */
export interface MotionState {
  /** Where the character faces (0 looks along +Z). */
  facing: number;
  lock: number;
  lockMove: number;
  /** The press whose lock is running. */
  lockSeq: number;
  pending: { seq: number; left: number; motion: Motion | null; facing: number } | null;
  dash: { seq: number; dirX: number; dirZ: number; speed: number; left: number } | null;
  buffered: { press: Press; left: number } | null;
}

export const STILL: MotionState = { facing: 0, lock: 0, lockMove: 1, lockSeq: 0, pending: null, dash: null, buffered: null };

/** One input step: where the player walks and looks, and the press it carries, if the client predicts one. */
export interface StepInput {
  moveX: number;
  moveZ: number;
  aimX: number;
  aimZ: number;
  press: Press | null;
}

// The server keeps its timers in f32; rounding the same way makes a lock end on the same tick.
const f32 = Math.fround;

const busy = (s: MotionState) => s.lock > 0 || s.pending !== null || s.dash !== null;

/** What Fighter::interrupt loses: the wind-up, the dash and the remembered press. */
const stopped = (s: MotionState): MotionState => ({ ...s, pending: null, dash: null, buffered: null });

/**
 * Mirrors inn::use_door: a doorway moves the player, turns them, and interrupts their move. The
 * door into the Crypt is not predicted: the server picks the room, and its answer snaps us there.
 */
function throughDoor(env: MoveEnv, pos: Vec2, s: MotionState): { pos: Vec2; state: MotionState } {
  const door = passage(env.tavern, pos.x, pos.z) ?? cryptExit(env.crypt, pos.x, pos.z);
  if (!door) return { pos, state: s };
  return { pos: { x: door.to_x, z: door.to_z }, state: { ...stopped(s), facing: door.to_facing } };
}

/** Mirrors fighter::begin once the client has checked everything but being busy. */
function begin(s: MotionState, press: Press): MotionState {
  const d = sanitizeDir(press.moveX, press.moveZ);
  const facing = press.slot === SLOT_DODGE && (d.x !== 0 || d.z !== 0) ? Math.atan2(d.x, d.z) : s.facing;
  return {
    ...s,
    lock: f32(press.def.lock),
    lockMove: press.def.lockMove,
    lockSeq: press.seq,
    pending: { seq: press.seq, left: f32(press.def.windup), motion: press.def.motion, facing },
  };
}

/**
 * One server tick of the player's own movement: World::step_player for one input, then the
 * player's part of fighter::advance_actions and of World::apply for Effect::Dash and
 * Effect::Teleport. `walk` is the server's speed_factor (statuses only).
 */
export function tickPlayer(
  env: MoveEnv,
  at: Vec2,
  state: MotionState,
  input: StepInput,
  speed: number,
  walk: number,
  dt: number,
): { pos: Vec2; state: MotionState; started: Press[] } {
  const tick = f32(dt);
  const started: Press[] = [];
  let s: MotionState = { ...state, lock: Math.max(f32(state.lock - tick), 0) };
  const aim = Math.hypot(input.aimX, input.aimZ);
  if (Number.isFinite(aim) && aim > 1e-4 && s.dash === null) s.facing = Math.atan2(input.aimX, input.aimZ);
  const factor = s.dash !== null ? 0 : walk * (s.lock > 0 ? s.lockMove : 1);
  let door = throughDoor(env, stepPosition(env, at, input.moveX, input.moveZ, speed * factor, dt), s);
  let pos = door.pos;
  s = door.state;

  const press = input.press;
  if (press) {
    if (!busy(s)) {
      s = { ...begin(s, press), buffered: null };
      started.push(press);
    } else if (press.slot !== SLOT_ATTACK) {
      // A held attack repeats by itself; only skills and the dodge are remembered.
      s = { ...s, buffered: { press, left: f32(BUFFER_SECONDS) } };
    }
  }
  if (s.buffered) {
    const kept = s.buffered.press;
    const left = f32(s.buffered.left - tick);
    s = { ...s, buffered: null };
    if (left > 0) {
      if (busy(s)) s = { ...s, buffered: { press: kept, left } };
      else {
        s = begin(s, kept);
        started.push(kept);
      }
    }
  }

  if (s.dash) {
    const dash = s.dash;
    pos = stepPosition(env, pos, dash.dirX, dash.dirZ, dash.speed, dt);
    const left = f32(dash.left - tick);
    s = { ...s, dash: left <= 1e-4 ? null : { ...dash, left } };
  }
  let due: MotionState["pending"] = null;
  if (s.pending) {
    const left = f32(s.pending.left - tick);
    if (left <= 1e-4) {
      due = s.pending;
      s = { ...s, pending: null };
    } else s = { ...s, pending: { ...s.pending, left } };
  }
  door = throughDoor(env, pos, s);
  pos = door.pos;
  s = door.state;

  if (due?.motion) {
    const dirX = Math.sin(due.facing);
    const dirZ = Math.cos(due.facing);
    if (due.motion.type === "Dash") {
      const { distance, duration } = due.motion;
      s = { ...s, dash: { seq: due.seq, dirX, dirZ, speed: f32(distance / duration), left: f32(duration) } };
    } else {
      // Walked in unit steps, as on the server, so walls stop a blink the way they stop a walk.
      let left = f32(due.motion.distance);
      while (left > 0) {
        const stride = Math.min(left, 1);
        pos = stepPosition(env, pos, dirX, dirZ, stride, 1);
        left = f32(left - stride);
      }
    }
  }
  return { pos, state: s, started };
}

/** Loses what came of presses the server refused. */
function forget(s: MotionState, refused: ReadonlySet<number>): MotionState {
  if (refused.size === 0) return s;
  return {
    ...s,
    ...(refused.has(s.lockSeq) ? { lock: 0, lockMove: 1 } : {}),
    pending: s.pending && refused.has(s.pending.seq) ? null : s.pending,
    dash: s.dash && refused.has(s.dash.seq) ? null : s.dash,
    buffered: s.buffered && refused.has(s.buffered.press.seq) ? null : s.buffered,
  };
}

interface PendingInput extends StepInput {
  seq: number;
  /** The move as predicted after this input. */
  after: MotionState;
}

/** Corrections at least this large are teleports: show them at once. */
const SNAP_DISTANCE = 6;
/** How quickly a small correction is eased in, per second. */
const EASE_RATE = 14;
/** Refused presses older than this many inputs can no longer matter. */
const REFUSED_MEMORY = 100;

export class Predictor {
  pos: Vec2;
  /** The server's walking multiplier from statuses (SelfState.speed_factor). */
  speedFactor = 1;
  /** The player's own move as predicted after the latest input. */
  state: MotionState;
  private prev: Vec2;
  /** What is shown minus what is true; shrinks to zero so corrections do not pop. */
  private offset: Vec2 = { x: 0, z: 0 };
  private pending: PendingInput[] = [];
  /** The move as predicted after the latest input the server has acknowledged. */
  private acked: MotionState;
  /** Presses the server refused; whatever they started is forgotten on replay. */
  private refused = new Set<number>();
  private seq = 0;
  private env: MoveEnv;
  private speed: number;
  private dt: number;

  constructor(env: MoveEnv, speed: number, dt: number, start: Vec2, facing = 0) {
    this.env = env;
    this.speed = speed;
    this.dt = dt;
    this.pos = start;
    this.prev = start;
    this.state = { ...STILL, facing };
    this.acked = this.state;
  }

  private tick(pos: Vec2, state: MotionState, input: StepInput) {
    return tickPlayer(this.env, pos, state, input, this.speed, this.speedFactor, this.dt);
  }

  /**
   * Applies one fixed step locally and returns its sequence number and the presses that started
   * on it. `press` is a move the client has checked the server will accept once the player is free.
   */
  applyLocal(
    moveX: number,
    moveZ: number,
    aimX = 0,
    aimZ = 0,
    press: { slot: number; def: MoveDef } | null = null,
  ): { seq: number; started: Press[] } {
    this.seq += 1;
    const seq = this.seq;
    const input: StepInput = { moveX, moveZ, aimX, aimZ, press: press ? { seq, slot: press.slot, moveX, moveZ, def: press.def } : null };
    const t = this.tick(this.pos, this.state, input);
    this.pending.push({ ...input, seq, after: t.state });
    this.prev = this.pos;
    this.pos = t.pos;
    this.state = t.state;
    // A door moves us hundreds of units: show the arrival, not a slide across the map.
    if (Math.hypot(this.pos.x - this.prev.x, this.pos.z - this.prev.z) >= SNAP_DISTANCE) {
      this.prev = this.pos;
      this.offset = { x: 0, z: 0 };
    }
    return { seq, started: t.started };
  }

  /** The server refused the press made with input `seq`: the next reconcile forgets its move. */
  cancel(seq: number): void {
    this.refused.add(seq);
  }

  /** A stun or death: the move in progress and any remembered press are lost, as Fighter::interrupt does. */
  interrupt(): void {
    this.acked = stopped(this.acked);
    for (const p of this.pending) p.after = stopped(p.after);
    this.state = stopped(this.state);
  }

  /** Rebases on the server position and replays inputs it has not processed yet. */
  reconcile(serverPos: Vec2, lastSeq: number): void {
    const done = this.pending.filter((p) => p.seq <= lastSeq);
    if (done.length > 0) this.acked = done[done.length - 1]!.after;
    this.pending = this.pending.filter((p) => p.seq > lastSeq);
    this.refused = new Set([...this.refused].filter((seq) => seq > lastSeq - REFUSED_MEMORY));
    this.acked = forget(this.acked, this.refused);
    let pos = serverPos;
    let state = this.acked;
    for (const p of this.pending) {
      const press = p.press && !this.refused.has(p.press.seq) ? p.press : null;
      const t = this.tick(pos, state, { ...p, press });
      pos = t.pos;
      state = t.state;
      p.after = state;
    }
    this.state = state;
    const dx = pos.x - this.pos.x;
    const dz = pos.z - this.pos.z;
    if (Math.hypot(dx, dz) >= SNAP_DISTANCE) {
      this.prev = pos;
      this.offset = { x: 0, z: 0 };
    } else {
      // Shift the interpolation start with the correction and carry the difference as an
      // offset, so the picture stays where it was and eases toward the truth.
      this.prev = { x: this.prev.x + dx, z: this.prev.z + dz };
      this.offset = { x: this.offset.x - dx, z: this.offset.z - dz };
    }
    this.pos = pos;
  }

  /** Call once per frame. */
  decay(dt: number): void {
    const keep = Math.exp(-EASE_RATE * dt);
    this.offset = { x: this.offset.x * keep, z: this.offset.z * keep };
  }

  renderPos(alpha: number): Vec2 {
    return {
      x: this.prev.x + (this.pos.x - this.prev.x) * alpha + this.offset.x,
      z: this.prev.z + (this.pos.z - this.prev.z) * alpha + this.offset.z,
    };
  }
}
