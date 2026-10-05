import type { Song } from "../song";

const VERSE = [
  "E5 - E5 . G5 . E5 . D5 - B4 - . . . .",
  "C5 - C5 . E5 . C5 . B4 - G4 - . . . .",
  "D5 - D5 . G5 . D5 . B4 - D5 - G5 - - -",
  "F#5 - - - E5 - D5 - A4 - - - . . . .",
].join(" | ");

const HOOK = [
  "G5 - G5 - E5 - G5 - A5 - G5 - E5 - D5 -",
  "F#5 - F#5 - D5 - F#5 - A5 - - - B5 - A5 -",
  "F#5 - F#5 - D5 - F#5 - B5 - A5 - F#5 - D5 -",
  "E5 - - - - - - - B4 - D5 - E5 - G5 -",
].join(" | ");

/** Driving adventure synth-pop: off on a quest. */
export const wilds: Song = {
  name: "Wilds",
  bpm: 124,
  key: "E",
  scale: "minor",
  sections: {
    A: { chords: "Em C G D", bars: 8 },
    B: { chords: "C D Bm Em", bars: 8 },
  },
  day: { pad: "supersaw", pluck: "pluck", lead: "lead", arp: "pluck", bass: "bass", drums: "pop" },
  night: { pad: "softPad", pluck: "marimba", lead: "flute", arp: "bell", bass: "bass", drums: "soft" },
  layers: [
    { role: "pad", part: { kind: "chords", pattern: "sustain" }, from: 1, gain: 0.4 },
    { role: "pluck", part: { kind: "chords", pattern: "charleston" }, from: 1, gain: 0.45 },
    { role: "lead", part: { kind: "line", notes: VERSE }, from: 1, section: "A", gain: 0.75 },
    { role: "bass", part: { kind: "bass", pattern: "root-eighths" }, from: 2 },
    { role: "arp", part: { kind: "arp", pattern: "up" }, from: 2, sparkle: true, gain: 0.3 },
    {
      role: "drums",
      part: {
        kind: "drums",
        main: { kick: "x...x...x...x...", snare: "....x.......x...", hat: "x.x.x.x.x.x.x.x." },
        fill: { kick: "x...x...x...x...", snare: "....x.......xxxx", hat: "x.x.x.x.x.x....." },
        night: { kick: "x.......x.......", snare: "........x.......", hat: "x.x.x.x.x.x.x.x." },
      },
      from: 2,
    },
    { role: "drums", part: { kind: "drums", main: { open: "..x...x...x...x.", clap: "....x.......x..." } }, from: 3, gain: 0.6 },
    { role: "pluck", part: { kind: "chords", pattern: "pulse-eighths", octave: 5 }, from: 3, section: "B", gain: 0.3 },
    { role: "lead", part: { kind: "hook" }, from: 3, section: "B" },
  ],
  hook: HOOK,
  pickup: { role: "lead", notes: ". . . . . . . . B4 - D5 - E5 - G5 -", drums: { snare: "........x.x.xxxx" } },
};
