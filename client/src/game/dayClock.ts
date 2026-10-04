/** The server's time of day, run on locally between its reminders. */
export class DayClock {
  private seconds = 0;
  private syncedAt = 0;

  /** `fullDay` is the length of a day in seconds. */
  constructor(private fullDay: number) {}

  /** The server said it is `seconds` after dawn; `nowMs` is when we heard. */
  sync(seconds: number, nowMs: number): void {
    this.seconds = seconds;
    this.syncedAt = nowMs;
  }

  /** Seconds after dawn at `nowMs`. */
  at(nowMs: number): number {
    return (this.seconds + (nowMs - this.syncedAt) / 1000) % this.fullDay;
  }
}
