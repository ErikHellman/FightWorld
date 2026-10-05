import { describe, expect, it } from "vitest";
import type { Song } from "./song";
import { validateSong } from "./validate";

const GOOD: Song = {
  name: "Test",
  bpm: 120,
  key: "C",
  scale: "major",
  sections: { A: { chords: "C G Am F", bars: 4 }, B: { chords: "F G", bars: 4 } },
  day: { pad: "softPad", lead: "lead", drums: "pop" },
  night: { pad: "softPad", lead: "flute", drums: "soft" },
  layers: [
    { role: "pad", part: { kind: "chords", pattern: "sustain" }, from: 1 },
    { role: "drums", part: { kind: "drums", main: { kick: "x...x...x...x..." } }, from: 2 },
    { role: "lead", part: { kind: "hook" }, from: 3, section: "B" },
  ],
  hook: "C5 - - - E5 - - - G5 - - - E5 - - -",
};

const BAR = "C5 . . . . . . . . . . . . . . .";

describe("validateSong", () => {
  it("passes a good song", () => {
    expect(validateSong(GOOD)).toEqual([]);
  });

  it("says what is wrong with a bad one", () => {
    const cases: [Partial<Song>, RegExp][] = [
      [{ bpm: 20 }, /tempo 20/],
      [{ swing: 2 }, /swing 2/],
      [{ key: "H" }, /key "H"/],
      [{ sections: { ...GOOD.sections, A: { chords: "C G Am", bars: 4 } } }, /3 chords do not divide/],
      [{ sections: { ...GOOD.sections, B: { chords: "F Gx", bars: 4 } } }, /"Gx" is not a chord/],
      [{ sections: { ...GOOD.sections, A: { chords: "C", bars: 6 } } }, /6 bars/],
      [{ night: { pad: "softPad", drums: "soft" } }, /night palette has nothing for lead/],
      [{ hook: "C5 - - - E5" }, /hook: bar 1 has 5 steps/],
      [{ hook: "C5 - - - F#5 - - - G5 - - - E5 - - -" }, /F#5 is not in C major/],
      [{ layers: [...GOOD.layers, { role: "drums", part: { kind: "drums", main: { kick: "x..." } }, from: 2 }] }, /16/],
      [{ layers: [...GOOD.layers, { role: "drums", part: { kind: "drums", main: {} }, from: 2 }] }, /no drums/],
      [{ layers: [...GOOD.layers, { role: "pad", part: { kind: "drums", main: { kick: "x...x...x...x..." } }, from: 2 }] }, /go together/],
      [{ layers: [...GOOD.layers, { role: "pad", part: { kind: "chords", pattern: "sustain" }, from: 1, gain: 0 }] }, /gain 0/],
      [{ layers: [...GOOD.layers, { role: "pad", part: { kind: "chords", pattern: "sustain", octave: 9 }, from: 1 }] }, /octave 9/],
      [{ layers: GOOD.layers.slice(0, 2) }, /no layer plays the hook/],
      [{ layers: [...GOOD.layers, { role: "lead", part: { kind: "line", notes: [BAR, BAR, BAR].join(" | ") }, from: 1 }] }, /3 bars do not divide/],
      [{ pickup: { role: "lead", notes: [BAR, BAR].join(" | ") } }, /pickup is 2 bars/],
      [{ pickup: { role: "keys", notes: BAR } }, /day palette has nothing for keys/],
    ];
    for (const [change, problem] of cases) expect(validateSong({ ...GOOD, ...change }).join("\n")).toMatch(problem);
  });
});
