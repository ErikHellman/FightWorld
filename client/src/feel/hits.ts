import type { Event } from "../protocol/Event";
import { BOSS_SHAKE, skillCue } from "./cues";
import type { Settings } from "./settings";

// Mirrors the HIT_* constants in crates/protocol/src/lib.rs.
export const HIT = { heavy: 1, blocked: 2, stagger: 4, knockback: 8 } as const;

/** Boss slams shake players this close (metres), fading to nothing at the edge. */
export const SLAM_RADIUS = 15;
export const FLASH_WHITE = 0xffffff;
export const FLASH_GREY = 0x8a8a8a;

export type DamageEvent = Extract<Event, { type: "Damage" }>;
export type HealedEvent = Extract<Event, { type: "Healed" }>;
export type BurstEvent = Extract<Event, { type: "Burst" }>;
export type NumberStyle = "dealt" | "dealt-heavy" | "taken" | "blocked" | "other" | "heal";
export interface HitNumber {
  text: string;
  style: NumberStyle;
}
export type Reaction = "flinch" | "block" | "stagger";

/** Everything a hit should look like on this client. */
export interface HitFeedback {
  number: HitNumber | null;
  /** Colour of the target's flash. */
  flash: number;
  react: Reaction;
  /** Entities whose animation holds, and for how long; only when the player is involved. */
  freeze: { ids: number[]; seconds: number } | null;
  /** Camera trauma to add. */
  shake: number;
}

function numberStyle(e: DamageEvent, me: number, all: boolean): NumberStyle | null {
  const blocked = (e.flags & HIT.blocked) !== 0;
  if (e.target === me) return blocked ? "blocked" : "taken";
  if (e.attacker === me) return blocked ? "blocked" : (e.flags & HIT.heavy) !== 0 ? "dealt-heavy" : "dealt";
  return all ? "other" : null;
}

/** How a hit shows, given who this client is and how far the hit landed from them. */
export function hitFeedback(e: DamageEvent, me: number, settings: Settings): HitFeedback {
  const cue = skillCue(e.source);
  const involved = e.target === me || e.attacker === me;
  const blocked = (e.flags & HIT.blocked) !== 0;
  const heavy = (e.flags & HIT.heavy) !== 0;
  const style = numberStyle(e, me, settings.allNumbers);

  // A boss's slam shakes bystanders through its burst (burstShake), whether or not it hits them.
  const shake = settings.shake && heavy && involved ? cue.shake : 0;

  const ids = [e.target, ...(e.attacker !== null ? [e.attacker] : [])];
  return {
    number: style ? { text: e.amount === 0 ? "Blocked" : String(e.amount), style } : null,
    flash: blocked ? FLASH_GREY : FLASH_WHITE,
    react: (e.flags & HIT.stagger) !== 0 ? "stagger" : blocked ? "block" : "flinch",
    freeze: involved ? { ids, seconds: cue.hitStop } : null,
    shake,
  };
}

/** The green number for healing, if this client should see it. */
export function healNumber(e: HealedEvent, me: number, settings: Settings): HitNumber | null {
  return e.target === me || settings.allNumbers ? { text: `+${e.amount}`, style: "heal" } : null;
}

/** The shake for a batch of hits that land together: the largest, not the sum. */
export function strongestShake(shakes: number[]): number {
  return Math.max(0, ...shakes);
}

/**
 * The shake an area burst gives this client `distanceToMe` metres from its centre: only a boss's
 * slam, felt by everyone near it whether or not it hits them, fading to nothing at SLAM_RADIUS.
 */
export function burstShake(e: BurstEvent, settings: Settings, distanceToMe: number): number {
  const cue = skillCue(e.source);
  if (!settings.shake || cue.shake < BOSS_SHAKE || distanceToMe >= SLAM_RADIUS) return 0;
  return cue.shake * (1 - distanceToMe / SLAM_RADIUS);
}
