import { describe, expect, it } from "vitest";
import { FakeContext, FakeGain, reaches } from "../../audio/fakeAudio";
import { DRUMS, KITS } from "../song";
import { KIT_DEFS, drumEnd, makeNoise, playDrum } from "./drums";

describe("drums", () => {
  it("every drum of every kit plays into its output and stops when it has rung out", () => {
    for (const kit of KITS) {
      for (const drum of DRUMS) {
        const ctx = new FakeContext();
        const out = new FakeGain();
        playDrum(ctx, out, makeNoise(ctx, () => 0.5), kit, drum, 1, 1, () => 0);
        const sources = [...ctx.oscillators, ...ctx.sources];
        expect(sources.length, `${kit} ${drum}`).toBeGreaterThan(0);
        for (const s of sources) {
          expect(s.startedAt, `${kit} ${drum}`).toBe(1);
          expect(s.stoppedAt, `${kit} ${drum}`).toBe(drumEnd(kit, drum, 1));
        }
        expect(sources.some((s) => reaches(s, out)), `${kit} ${drum}`).toBe(true);
      }
    }
  });

  it("a kick falls in pitch", () => {
    const ctx = new FakeContext();
    playDrum(ctx, new FakeGain(), makeNoise(ctx, () => 0.5), "pop", "kick", 2, 1);
    const { kick } = KIT_DEFS.pop;
    expect(ctx.oscillators[0]!.frequency.events).toEqual([
      ["set", kick.from, 2],
      ["target", kick.to, 2],
    ]);
  });

  it("starts noise somewhere different in its buffer each hit", () => {
    const ctx = new FakeContext();
    const noise = makeNoise(ctx, () => 0.5);
    playDrum(ctx, new FakeGain(), noise, "pop", "hat", 0, 1, () => 0);
    playDrum(ctx, new FakeGain(), noise, "pop", "hat", 0, 1, () => 0.9);
    expect(ctx.sources[0]!.offset).toBe(0);
    expect(ctx.sources[1]!.offset).toBeCloseTo(0.9 * (noise.duration - 0.5));
  });

  it("makes a second of white noise", () => {
    const ctx = new FakeContext();
    const noise = makeNoise(ctx, () => 1);
    expect(noise.length).toBe(ctx.sampleRate);
    expect(noise.getChannelData(0)[0]).toBe(1);
  });

  it("lets go of everything it made once the hit has ended", () => {
    const ctx = new FakeContext();
    playDrum(ctx, new FakeGain(), makeNoise(ctx, () => 0.5), "big", "snare", 0, 1);
    // The hook is on the first oscillator when there is one, else on the first noise source.
    (ctx.oscillators[0] ?? ctx.sources[0])!.end();
    for (const g of ctx.gains) expect(g.connections).toHaveLength(0);
    for (const s of [...ctx.sources, ...ctx.oscillators]) expect(s.connections).toHaveLength(0);
  });
});
