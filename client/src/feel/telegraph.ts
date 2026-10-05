import type { Area } from "../protocol/Area";
import { FLAG } from "../ui/status";
import type { SkillCue } from "./cues";

/** Anyone else's heavy move. */
export const TELEGRAPH_RED = 0xff3b30;
/** The player's own: a faint white outline. */
export const OWN_OUTLINE = 0xffffff;
/** A wind-up shorter than this is too quick to fill; its telegraph shows full at once. */
export const MIN_FILL_SECONDS = 0.05;
/** Seconds the flash at release lasts. */
export const RELEASE_FLASH_SECONDS = 0.2;
/** While any of these is set the move in progress is cancelled, as Fighter::interrupt does. */
export const INTERRUPTING = FLAG.stunned | FLAG.staggered | FLAG.dead;

export interface TelegraphStyle {
  color: number;
  opacity: number;
  outlineOnly: boolean;
}

/** How `maker`'s move is drawn on the ground for player `me`; null when it is not. */
export function telegraphStyle(cue: SkillCue, area: Area | null, maker: number, me: number): TelegraphStyle | null {
  if (!cue.telegraph || !area) return null;
  return maker === me
    ? { color: OWN_OUTLINE, opacity: 0.4, outlineOnly: true }
    : { color: TELEGRAPH_RED, opacity: 0.85, outlineOnly: false };
}

/** How far a telegraph has filled `age` seconds into a `windup`. */
export function telegraphFill(age: number, windup: number): number {
  if (windup < MIN_FILL_SECONDS) return 1;
  return Math.max(0, Math.min(1, age / windup));
}

/** The release flash `since` seconds after the move went off: 1 falling to 0. */
export function releaseFlash(since: number): number {
  return Math.max(0, 1 - since / RELEASE_FLASH_SECONDS);
}
