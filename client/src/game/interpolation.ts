export interface Sample {
  t: number;
  x: number;
  z: number;
  facing: number;
  moving: boolean;
}

const MAX_SAMPLES = 20;

export function lerpAngle(a: number, b: number, t: number): number {
  let d = (b - a) % (Math.PI * 2);
  if (d > Math.PI) d -= Math.PI * 2;
  if (d < -Math.PI) d += Math.PI * 2;
  return a + d * t;
}

export class SnapshotBuffer {
  private samples: Sample[] = [];

  push(sample: Sample): void {
    this.samples.push(sample);
    if (this.samples.length > MAX_SAMPLES) this.samples.shift();
  }

  /** Forgets every sample, so the next one is drawn as is rather than blended with stale ones. */
  clear(): void {
    this.samples = [];
  }

  sample(renderTime: number): Sample | null {
    const s = this.samples;
    if (s.length === 0) return null;
    if (renderTime <= s[0].t) return s[0];
    const last = s[s.length - 1];
    if (renderTime >= last.t) return last;
    for (let i = s.length - 2; i >= 0; i--) {
      const a = s[i];
      const b = s[i + 1];
      if (renderTime >= a.t) {
        const k = (renderTime - a.t) / (b.t - a.t);
        return {
          t: renderTime,
          x: a.x + (b.x - a.x) * k,
          z: a.z + (b.z - a.z) * k,
          facing: lerpAngle(a.facing, b.facing, k),
          moving: b.moving,
        };
      }
    }
    return s[0];
  }
}
