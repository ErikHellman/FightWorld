import { describe, expect, it } from "vitest";
import { FakeContext, FakeGain } from "../../audio/fakeAudio";
import { Synth } from "./synth";
import { VoicePool } from "./voices";

describe("Synth", () => {
  it("plays a note or a drum only when a voice is free, making nothing for one it skips", () => {
    const ctx = new FakeContext();
    const synth = new Synth(ctx, () => 0.5, new VoicePool(1));
    const out = new FakeGain();
    expect(synth.note("pluck", { midi: 60, at: 0, dur: 0.1, vel: 1 }, out)).toBe(true);
    const made = ctx.oscillators.length;
    expect(synth.drum("pop", "kick", 0.05, 1, out)).toBe(false);
    expect(ctx.oscillators.length).toBe(made);
    expect(synth.prune(1)).toBe(0);
    expect(synth.drum("pop", "kick", 1, 1, out)).toBe(true);
    expect(ctx.oscillators.length).toBe(made + 1);
  });
});
