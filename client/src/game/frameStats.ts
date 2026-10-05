/** Frame times over the last few seconds, and what the renderer drew, for the `?stats` readout. */

/** A frame longer than this is a stutter. */
export const SLOW_FRAME_MS = 50;
/** A gap longer than this is a paused page (a hidden tab), not a frame. */
export const PAUSE_MS = 1000;

export interface FrameReading {
  /** Frames a second over the window. */
  fps: number;
  /** The slowest frame in the window, in ms. */
  worstMs: number;
  /** The frame time 95 frames in 100 beat, in the window. */
  p95Ms: number;
  /** Frames slower than `SLOW_FRAME_MS` since counting began. */
  slow: number;
}

/** What the renderer drew in its last frame, and what it holds. */
export interface DrawReading {
  calls: number;
  triangles: number;
  programs: number;
  geometries: number;
  textures: number;
}

export class FrameStats {
  private frames: { at: number; ms: number }[] = [];
  private slow = 0;

  constructor(private readonly windowMs = 5000) {}

  /** A frame that ended at `now` (ms) and took `ms`. */
  add(now: number, ms: number): void {
    if (ms > PAUSE_MS) return;
    this.frames.push({ at: now, ms });
    if (ms > SLOW_FRAME_MS) this.slow++;
    while (this.frames.length > 0 && this.frames[0].at <= now - this.windowMs) this.frames.shift();
  }

  read(): FrameReading {
    const n = this.frames.length;
    if (n === 0) return { fps: 0, worstMs: 0, p95Ms: 0, slow: this.slow };
    const sorted = this.frames.map((f) => f.ms).sort((a, b) => a - b);
    const total = sorted.reduce((sum, ms) => sum + ms, 0);
    return {
      fps: total > 0 ? (n * 1000) / total : 0,
      worstMs: sorted[n - 1],
      p95Ms: sorted[Math.ceil(n * 0.95) - 1],
      slow: this.slow,
    };
  }
}

/** Whether the page's address asks for the readout (`?stats`). */
export function statsWanted(search: string): boolean {
  return new URLSearchParams(search).has("stats");
}

export function statsText(f: FrameReading, d: DrawReading): string {
  const frames = `${f.fps.toFixed(0)} fps · worst ${f.worstMs.toFixed(0)} ms · p95 ${f.p95Ms.toFixed(0)} ms · over ${SLOW_FRAME_MS} ms: ${f.slow}`;
  const draws = `${d.calls} draws · ${(d.triangles / 1000).toFixed(0)}k triangles · ${d.programs} programs · ${d.geometries} geometries · ${d.textures} textures`;
  return `${frames}\n${draws}`;
}
