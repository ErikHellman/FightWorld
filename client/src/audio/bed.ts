import type { AudioOut, BufferLike, GainLike, NodeLike, SourceLike } from "./mixer";

/** Seconds each copy of a loop fades in and out over, overlapping the next (at most a quarter of the loop). */
export const CROSSFADE = 1.5;
/** Time constant (seconds) of a change of level: rain setting in, walking into the tavern. */
export const LEVEL_GLIDE = 1;
/** Levels below this count as off: no new copies start. */
const OFF = 0.001;
/** Seconds ahead of its time a copy is started, so a slow frame does not leave a gap. */
const LOOKAHEAD = 0.5;

/**
 * An ambience bed: a long recording played over and over, each copy fading into the next, so the
 * seam (and any padding the MP3 adds) is never heard. Silent until given a level, and until audio may start.
 */
export class Bed {
  private ctx: AudioOut;
  private buffer: () => BufferLike | null;
  private gain: GainLike;
  private level = 0;
  private copies: { source: SourceLike; ends: number }[] = [];
  /** When the next copy should start; null when none is due. */
  private next: number | null = null;

  constructor(ctx: AudioOut, out: NodeLike, buffer: () => BufferLike | null) {
    this.ctx = ctx;
    this.buffer = buffer;
    this.gain = ctx.createGain();
    this.gain.gain.value = 0;
    this.gain.connect(out);
  }

  /** How loud the bed plays, 0 to 1; it glides there. */
  setLevel(level: number): void {
    const target = Math.max(0, Math.min(1, level));
    if (Math.abs(target - this.level) < 1e-3) return;
    this.level = target;
    this.gain.gain.setTargetAtTime(target, this.ctx.currentTime, LEVEL_GLIDE);
  }

  /** Starts the next copy when it is due; call every frame. */
  update(): void {
    if (this.ctx.state !== "running") return;
    const now = this.ctx.currentTime;
    this.copies = this.copies.filter((copy) => copy.ends > now);
    if (this.level < OFF) {
      if (this.copies.length === 0) this.next = null;
      return;
    }
    if (this.next !== null && now < this.next - LOOKAHEAD) return;
    const buffer = this.buffer();
    if (!buffer) return;
    const start = Math.max(now, this.next ?? now);
    const end = start + buffer.duration;
    const fade = Math.min(CROSSFADE, buffer.duration / 4);
    const source = this.ctx.createBufferSource();
    source.buffer = buffer;
    const envelope = this.ctx.createGain();
    envelope.gain.setValueAtTime(0, start);
    envelope.gain.linearRampToValueAtTime(1, start + fade);
    envelope.gain.setValueAtTime(1, end - fade);
    envelope.gain.linearRampToValueAtTime(0, end);
    source.connect(envelope);
    envelope.connect(this.gain);
    source.onended = () => {
      source.disconnect();
      envelope.disconnect();
    };
    source.start(start);
    source.stop(end);
    this.copies.push({ source, ends: end });
    this.next = end - fade;
  }

  /** Fades out over about a second and stops every copy. */
  stop(): void {
    const t = this.ctx.currentTime;
    this.level = 0;
    this.gain.gain.setTargetAtTime(0, t, 0.3);
    for (const copy of this.copies) copy.source.stop(t + 1);
    this.copies = [];
    this.next = null;
  }
}
