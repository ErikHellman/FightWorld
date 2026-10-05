import type { Event } from "../protocol/Event";

/**
 * Whether an event plays as soon as it arrives: it is about this client's own character, which
 * is drawn in the present. Other fighters are drawn in the past, so their moves, hits, heals,
 * shots and bursts wait until the interpolated timeline reaches them.
 */
export function playsNow(event: Event, me: number, myShots: ReadonlySet<number>): boolean {
  switch (event.type) {
    case "Action":
      return event.id === me;
    case "Damage":
      return event.target === me || event.attacker === me;
    case "Healed":
      return event.target === me;
    case "Shot":
      return event.owner === me;
    case "ShotEnded":
      return myShots.has(event.id);
    case "Burst":
      return event.owner === me;
    default:
      return true;
  }
}

/** Events held back by a fixed delay, handed over in arrival order. */
export class EventDelay {
  private queue: { due: number; event: Event }[] = [];
  private delayMs: number;

  constructor(delayMs: number) {
    this.delayMs = delayMs;
  }

  push(event: Event, now: number): void {
    this.queue.push({ due: now + this.delayMs, event });
  }

  /** How many milliseconds overdue the oldest waiting event is at `now`: more than a frame or two only after a stall, such as a hidden tab. */
  lateness(now: number): number {
    const first = this.queue[0];
    return first && first.due <= now ? now - first.due : 0;
  }

  /** The events whose time has come, oldest first. */
  take(now: number): Event[] {
    let n = 0;
    while (n < this.queue.length && this.queue[n]!.due <= now) n += 1;
    return this.queue.splice(0, n).map((held) => held.event);
  }
}
