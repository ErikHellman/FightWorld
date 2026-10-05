import { describe, expect, it } from "vitest";
import { FakeContext, FakeGain, reaches } from "../../audio/fakeAudio";
import { INSTRUMENTS } from "../song";
import { PRESETS, noteEnd, playNote } from "./instruments";

describe("instruments", () => {
  it("every instrument plays into its output, starting at the note and stopping when it has died away", () => {
    for (const inst of INSTRUMENTS) {
      const ctx = new FakeContext();
      const out = new FakeGain();
      playNote(ctx, out, inst, { midi: 60, at: 1, dur: 0.5, vel: 0.8 });
      expect(ctx.oscillators.length, inst).toBeGreaterThan(0);
      for (const o of ctx.oscillators) {
        expect(o.startedAt, inst).toBe(1);
        expect(o.stoppedAt, inst).toBe(noteEnd(inst, 1, 0.5));
      }
      expect(reaches(ctx.oscillators[0], out), inst).toBe(true);
    }
  });

  it("dies away after its hold plus its release, never before the attack is done", () => {
    expect(noteEnd("softPad", 2, 1)).toBe(2 + 1 + PRESETS.softPad.env.release);
    expect(noteEnd("softPad", 2, 0)).toBe(2 + PRESETS.softPad.env.attack + PRESETS.softPad.env.release);
  });

  it("rises to its level times the velocity, and lets go after the hold", () => {
    const ctx = new FakeContext();
    const out = new FakeGain();
    playNote(ctx, out, "softPad", { midi: 60, at: 2, dur: 1, vel: 0.5 });
    const amp = ctx.gains.find((g) => g.connections.includes(out))!;
    expect(amp.gain.events).toContainEqual(["ramp", PRESETS.softPad.gain * 0.5, 2 + PRESETS.softPad.env.attack]);
    expect(amp.gain.events.at(-1)).toEqual(["target", 0, 3]);
  });

  it("sounds at the note's pitch", () => {
    const ctx = new FakeContext();
    playNote(ctx, new FakeGain(), "flute", { midi: 69, at: 0, dur: 1, vel: 1 });
    expect(ctx.oscillators[0]!.frequency.value).toBeCloseTo(440);
  });

  it("lets go of everything it made once the note has ended", () => {
    const ctx = new FakeContext();
    playNote(ctx, new FakeGain(), "bell", { midi: 72, at: 0, dur: 0.2, vel: 1 });
    ctx.oscillators[0]!.end();
    for (const o of ctx.oscillators) expect(o.connections).toHaveLength(0);
    for (const g of ctx.gains) expect(g.connections).toHaveLength(0);
  });
});
