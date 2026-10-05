import { FLAG } from "../ui/status";
import type { FxId } from "./fx";

export type StatusName = Exclude<keyof typeof FLAG, "dead">;
export type Attachment = "stars" | "sparks" | "vines" | "shield";

/** How a status shows on a body, from its snapshot flag (right for a client that joins mid-fight). */
export interface StatusCue {
  /** A glow over the body: colour, strength, and pulses per second (0 for steady). */
  glow: { color: number; level: number; pulse: number } | null;
  /** Something the body wears while the status lasts. */
  attach: Attachment | null;
  /** What the body gives off, one particle at a time. */
  emit: { fx: FxId; perSecond: number } | null;
  /** Sways as if dazed. */
  wobble: boolean;
  /** How see-through the body is, 1 for solid. */
  opacity: number;
}

const NONE: StatusCue = { glow: null, attach: null, emit: null, wobble: false, opacity: 1 };

/** In order of which glow shows when several statuses glow at once. */
export const STATUS_CUES: Record<StatusName, StatusCue> = {
  stunned: { ...NONE, attach: "stars" },
  staggered: { ...NONE, attach: "sparks", wobble: true },
  enraged: { ...NONE, glow: { color: 0xff3b2f, level: 0.45, pulse: 3 }, emit: { fx: "ember", perSecond: 6 } },
  slowed: { ...NONE, glow: { color: 0x7fc8ff, level: 0.35, pulse: 0 }, emit: { fx: "flake", perSecond: 5 } },
  protected: { ...NONE, glow: { color: 0xfff6d5, level: 0.25, pulse: 1.5 }, emit: { fx: "shimmer", perSecond: 4 } },
  blocking: { ...NONE, attach: "shield" },
  rooted: { ...NONE, attach: "vines" },
  // Only the hidden player sees themself; to everyone else they are not there at all.
  stealth: { ...NONE, opacity: 0.4 },
  regen: { ...NONE, emit: { fx: "mote", perSecond: 8 } },
};

const NAMES = Object.keys(STATUS_CUES) as StatusName[];

/** The statuses `flags` carries, in STATUS_CUES order; none for the dead. */
export function statusesOf(flags: number): StatusName[] {
  if ((flags & FLAG.dead) !== 0) return [];
  return NAMES.filter((name) => (flags & FLAG[name]) !== 0);
}

/** Which statuses came and went between two sets of flags. */
export function statusChanges(before: number, after: number): { on: StatusName[]; off: StatusName[] } {
  const was = new Set(statusesOf(before));
  const now = new Set(statusesOf(after));
  return { on: [...now].filter((n) => !was.has(n)), off: [...was].filter((n) => !now.has(n)) };
}

/** The glow a body shows for its statuses at `time` seconds; null for none. */
export function statusGlow(flags: number, time: number): { color: number; level: number } | null {
  for (const name of statusesOf(flags)) {
    const glow = STATUS_CUES[name].glow;
    if (!glow) continue;
    const level = glow.pulse > 0 ? glow.level * (0.8 + 0.2 * Math.sin(time * glow.pulse * Math.PI * 2)) : glow.level;
    return { color: glow.color, level };
  }
  return null;
}

/** How see-through a body's statuses make it. */
export function statusOpacity(flags: number): number {
  return Math.min(1, ...statusesOf(flags).map((name) => STATUS_CUES[name].opacity));
}
