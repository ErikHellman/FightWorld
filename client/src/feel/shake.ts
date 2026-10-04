/** The largest camera offset, in metres, at full trauma. */
export const MAX_SHAKE_OFFSET = 0.35;
/** Trauma lost per second; full trauma settles within a second. */
const DECAY = 1.4;

/**
 * Camera shake as decaying trauma: hits add trauma, time takes it away, and the
 * offset grows with its square so small hits barely move the view.
 */
export class Shake {
  private amount = 0;
  /** The last batch that added anything: when it began and the strongest hit counted so far. */
  private batch: { time: number; amount: number } | null = null;

  get trauma(): number {
    return this.amount;
  }

  add(amount: number): void {
    if (amount > 0) this.amount = Math.min(1, this.amount + amount);
  }

  /** Adds the strongest hit of a batch; batches within `window` seconds of the last count as one, so only the excess over what was already added is added. */
  addBatch(amount: number, time: number, window: number): void {
    if (!(amount > 0)) return;
    const last = this.batch;
    if (last && time - last.time <= window) {
      this.add(Math.max(0, amount - last.amount));
      last.amount = Math.max(last.amount, amount);
    } else {
      this.add(amount);
      this.batch = { time, amount };
    }
  }

  /** Advances by `dt` seconds and returns the offset along the camera's right and up at `time` seconds. */
  update(dt: number, time: number): { x: number; y: number } {
    this.amount = Math.max(0, this.amount - DECAY * dt);
    if (this.amount === 0) return { x: 0, y: 0 };
    const size = this.amount * this.amount * MAX_SHAKE_OFFSET;
    // Two incommensurate wobbles per axis: cheap, smooth and never repeating visibly.
    const x = (Math.sin(time * 61) * 0.6 + Math.sin(time * 37 + 1.3) * 0.4) * size;
    const y = (Math.sin(time * 53 + 2.1) * 0.6 + Math.sin(time * 29 + 0.4) * 0.4) * size;
    return { x, y };
  }
}
