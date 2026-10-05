import { describe, expect, it } from "vitest";
import { type BarNote, STRUM_LAG, arpBar, bassBar, chordBar } from "./patterns";
import { parseChord } from "./theory";

const C = parseChord("C")!;
const F = parseChord("F")!;
const G = parseChord("G")!;
const Am = parseChord("Am")!;
const steps = (bar: BarNote[]) => bar.map((n) => n.step);
const pitches = (bar: BarNote[]) => bar.map((n) => n.midi);

describe("pattern rules", () => {
  it("plays bass on the chord's root, in octave 2 by default", () => {
    expect(bassBar("root-whole", C, G)).toEqual([{ step: 0, steps: 16, midi: 36, vel: 1, lag: 0 }]);
    expect(steps(bassBar("root-quarters", Am, F))).toEqual([0, 4, 8, 12]);
    expect(new Set(pitches(bassBar("root-eighths", Am, F)))).toEqual(new Set([45]));
    expect(pitches(bassBar("octave-bounce", C, G))).toEqual([36, 48, 36, 48, 36, 48, 36, 48]);
    expect(pitches(bassBar("root-fifth", C, G))).toEqual([36, 31, 36, 31]);
    expect(steps(bassBar("offbeat", C, G))).toEqual([2, 6, 10, 14]);
    expect(steps(bassBar("syncopated", C, G))).toEqual([0, 3, 6, 10, 12]);
    expect(pitches(bassBar("root-whole", C, G, 3))).toEqual([48]);
  });

  it("walks root, third, fifth, then a step below the next root", () => {
    expect(pitches(bassBar("walking", C, F))).toEqual([36, 40, 43, 40]);
    expect(pitches(bassBar("walking", Am, F))).toEqual([45, 48, 52, 40]);
    expect(pitches(bassBar("walking", C, C)).at(-1)).toBe(45);
  });

  it("arpeggiates the chord over two octaves", () => {
    expect(arpBar("up", C)).toHaveLength(16);
    expect(pitches(arpBar("up", C)).slice(0, 7)).toEqual([60, 64, 67, 72, 76, 79, 60]);
    expect(pitches(arpBar("down", C)).slice(0, 3)).toEqual([79, 76, 72]);
    expect(pitches(arpBar("up-down", C)).slice(0, 11)).toEqual([60, 64, 67, 72, 76, 79, 76, 72, 67, 64, 60]);
    expect(steps(arpBar("eighths", C))).toEqual([0, 2, 4, 6, 8, 10, 12, 14]);
    expect(pitches(arpBar("alberti", C)).slice(0, 4)).toEqual([60, 67, 64, 67]);
  });

  it("strikes chords on each pattern's steps, a strum spread a little", () => {
    expect(chordBar("sustain", C)).toHaveLength(3);
    expect([...new Set(steps(chordBar("stab-offbeat", C)))]).toEqual([2, 6, 10, 14]);
    expect([...new Set(steps(chordBar("charleston", C)))]).toEqual([0, 6]);
    expect([...new Set(steps(chordBar("halves", C)))]).toEqual([0, 8]);
    const strum = chordBar("strum", C).filter((n) => n.step === 0);
    expect(strum.map((n) => n.lag)).toEqual([0, STRUM_LAG, 2 * STRUM_LAG]);
    expect(chordBar("pulse-eighths", G, 3).every((n) => n.midi >= 48 && n.midi < 60)).toBe(true);
  });
});
