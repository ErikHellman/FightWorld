import type { Song } from "../song";

const RIFF = [
  "C5 . C5 . Eb5 . C5 . G5 . . . F5 . Eb5 .",
  "C5 . C5 . Eb5 . C5 . Ab5 . . . G5 . F5 .",
  "Bb4 . Bb4 . Eb5 . Bb4 . G5 . . . F5 . Eb5 .",
  "D5 . D5 . F5 . D5 . Bb5 - - - . . . .",
].join(" | ");

const HOOK = [
  "Eb5 - Eb5 - C6 - - - Bb5 - Ab5 - G5 - Ab5 -",
  "F5 - F5 - D6 - - - C6 - Bb5 - Ab5 - Bb5 -",
  "G5 - G5 - Bb5 - D6 - Eb6 - D6 - Bb5 - G5 -",
  "C6 - - - - - - - G5 - Eb5 - C5 - . .",
].join(" | ");

/** A high-energy K-pop drop: supersaws, four on the floor, a hook to shout along to. */
export const boss: Song = {
  name: "Boss",
  bpm: 140,
  key: "C",
  scale: "minor",
  sections: {
    A: { chords: "Cm Ab Eb Bb", bars: 8 },
    B: { chords: "Ab Bb Gm Cm", bars: 8 },
  },
  day: { pad: "supersaw", keys: "supersaw", lead: "lead", arp: "pluck", bass: "bass", drums: "big" },
  night: { pad: "supersaw", keys: "supersaw", lead: "lead", arp: "bell", bass: "bass", drums: "big" },
  layers: [
    { role: "pad", part: { kind: "chords", pattern: "sustain" }, from: 1, gain: 0.45 },
    { role: "arp", part: { kind: "arp", pattern: "up" }, from: 1, gain: 0.35 },
    { role: "bass", part: { kind: "bass", pattern: "offbeat" }, from: 2 },
    {
      role: "drums",
      part: {
        kind: "drums",
        main: { kick: "x...x...x...x...", clap: "....x.......x...", hat: "..x...x...x...x." },
        fill: { kick: "x...x...x...x...", snare: "x.x.x.x.xxxxxxxx", hat: "..x...x...x...x." },
      },
      from: 2,
    },
    { role: "lead", part: { kind: "line", notes: RIFF }, from: 2, section: "A", gain: 0.7 },
    { role: "keys", part: { kind: "chords", pattern: "pulse-eighths" }, from: 3, section: "B", gain: 0.35 },
    { role: "drums", part: { kind: "drums", main: { open: "..x...x...x...x.", hat: "xxxxxxxxxxxxxxxx" } }, from: 3, gain: 0.45 },
    { role: "lead", part: { kind: "hook" }, from: 3, section: "B" },
  ],
  hook: HOOK,
  pickup: { role: "lead", notes: ". . . . . . . . G4 - C5 - Eb5 - G5 -", drums: { snare: "x.x.x.x.xxxxxxxx" } },
};
