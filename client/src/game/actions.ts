import type { Action } from "../protocol/Action";
import type { SelfState } from "../protocol/SelfState";
import type { SkillInfo } from "../protocol/SkillInfo";
import { FLAG } from "../ui/status";
import { BUFFER_SECONDS, type Press } from "./prediction";

/**
 * After a snapshot acknowledges a press, how long to wait for it to start before calling it
 * refused: the server may hold it in its buffer meanwhile.
 */
export const REFUSAL_WAIT_SECONDS = BUFFER_SECONDS + 0.1;
/** A confirmed prediction whose Action never arrives is forgotten after this long (ms). */
const FORGET_MS = 2000;
/** While any of these is set, the server starts nothing. */
const HELD = FLAG.dead | FLAG.stunned | FLAG.staggered;

const SLOTS: Record<Action, number | null> = { None: null, Attack: 0, Skill1: 1, Skill2: 2, Skill3: 3, Dodge: 4 };

/** The kit slot an action presses, as in `SelfState.cooldowns`. */
export function slotOf(action: Action): number | null {
  return SLOTS[action];
}

/** Seconds from the press until the move's blow lands: after the wind-up, and after a dash. */
export function blowAt(skill: SkillInfo): number {
  return skill.windup + (skill.motion?.type === "Dash" ? skill.motion.duration : 0);
}

/** What the client knows of its own character, for deciding whether a press can start. */
export interface SelfView {
  you: SelfState;
  /** Our own snapshot flags. */
  flags: number;
  /** Seconds since `you` arrived. */
  age: number;
  inRoom: boolean;
}

export interface Prediction {
  /** The input that carried the press. */
  seq: number;
  slot: number;
  /** When it started on this client (ms). */
  at: number;
  /** When a snapshot first acknowledged its input (ms). */
  ackedAt: number | null;
  /** The server started it: its Action was heard, or `action_seq` named it. */
  confirmed: boolean;
  /** Its Action has been heard, and was not replayed. */
  heard: boolean;
}

/** The player's predicted moves: whether a press may start, and what became of each. */
export class ActionPredictor {
  /** The input seq of the latest predicted move; rolling back anything older leaves its clip alone. */
  latest = 0;
  private kit: SkillInfo[];
  private predictions: Prediction[] = [];

  constructor(kit: SkillInfo[]) {
    this.kit = kit;
  }

  /** Not yet in the server's numbers: the cooldown and cost still have to be counted here. */
  private unreported(p: Prediction): boolean {
    return p.ackedAt === null || !p.confirmed;
  }

  private cooldown(slot: number, you: SelfState, age: number, now: number): number {
    let left = Math.max(0, (you.cooldowns[slot] ?? 0) - age);
    const skill = this.kit[slot];
    if (!skill) return left;
    for (const p of this.predictions) {
      if (p.slot === slot && this.unreported(p)) left = Math.max(left, skill.cooldown - (now - p.at) / 1000);
    }
    return left;
  }

  /**
   * Whether the server will start `slot`, now or once the current move ends: everything
   * fighter::begin and start_action check except being busy, which the predictor's mirror handles.
   */
  allows(slot: number, view: SelfView, now: number): boolean {
    const skill = this.kit[slot];
    if (!skill || view.inRoom || (view.flags & HELD) !== 0) return false;
    if (view.you.level < skill.unlock_level) return false;
    if (skill.motion !== null && (view.flags & FLAG.rooted) !== 0) return false;
    if (this.cooldown(slot, view.you, view.age, now) > 0) return false;
    const spent = this.predictions.filter((p) => this.unreported(p)).reduce((sum, p) => sum + (this.kit[p.slot]?.cost ?? 0), 0);
    return view.you.resource - spent >= skill.cost;
  }

  /** Seconds left on each slot, counting moves the server has not reported yet; for the skill bar. */
  cooldowns(you: SelfState, age: number, now: number): number[] {
    return you.cooldowns.map((_, slot) => this.cooldown(slot, you, age, now));
  }

  started(press: Press, now: number): void {
    this.predictions.push({ seq: press.seq, slot: press.slot, at: now, ackedAt: null, confirmed: false, heard: false });
    this.latest = press.seq;
  }

  /** The server says our character started the move in `slot`. True if it was predicted: do not replay it. */
  heard(slot: number): boolean {
    const p = this.predictions.find((q) => q.slot === slot && !q.heard);
    if (!p) return false;
    p.heard = true;
    p.confirmed = true;
    return true;
  }

  /** A snapshot arrived: confirms what `action_seq` names and returns the presses the server refused, oldest first. */
  snapshot(lastSeq: number, actionSeq: number, now: number): Prediction[] {
    for (const p of this.predictions) {
      if (p.ackedAt === null && p.seq <= lastSeq) p.ackedAt = now;
      if (p.seq === actionSeq) p.confirmed = true;
    }
    const refused = this.predictions.filter(
      (p) => !p.confirmed && p.ackedAt !== null && now - p.ackedAt >= REFUSAL_WAIT_SECONDS * 1000,
    );
    this.predictions = this.predictions.filter(
      (p) => !refused.includes(p) && !(p.confirmed && p.ackedAt !== null && (p.heard || now - p.at >= FORGET_MS)),
    );
    return refused;
  }
}
