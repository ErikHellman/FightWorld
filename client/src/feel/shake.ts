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

  get trauma(): number {
    return this.amount;
  }

  add(amount: number): void {
    if (amount > 0) this.amount = Math.min(1, this.amount + amount);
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
