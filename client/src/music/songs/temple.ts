import type { Song } from "../song";

const BELLS = [
  "G5 - - - Bb5 - - - Eb6 - - - - - - -",
  "C6 - - - Bb5 - - - G5 - - - - - - -",
  "Eb5 - - - G5 - - - C6 - - - Bb5 - - -",
  "F5 - - - - - - - . . . . . . . .",
].join(" | ");

const HOOK = [
  "C5 - Eb5 - F5 - G5 - - - F5 - Eb5 - - -",
  "F5 - G5 - Bb5 - - - G5 - F5 - Eb5 - - -",
  "G5 - - - Bb5 - - - C6 - Bb5 - G5 - - -",
  "Eb5 - - - - - - - C5 - - - - - - -",
].join(" | ");

/** Dreamy and still: bells over an airy pad, a pentatonic flute. */
export const temple: Song = {
  name: "Temple",
  bpm: 90,
  key: "Eb",
  scale: "pentatonic",
  sections: {
    A: { chords: "Ebmaj7 Abmaj7 Cm7 Bbsus4", bars: 8 },
    B: { chords: "Abmaj7 Bb Gm7 Cm7", bars: 8 },
  },
  day: { pad: "softPad", keys: "bell", arp: "musicBox", lead: "flute", bass: "subBass", drums: "soft" },
  night: { pad: "softPad", keys: "musicBox", arp: "bell", lead: "flute", bass: "subBass", drums: "soft" },
  layers: [
    { role: "pad", part: { kind: "chords", pattern: "sustain" }, from: 1, gain: 0.55 },
    { role: "keys", part: { kind: "line", notes: BELLS }, from: 1, section: "A", gain: 0.7 },
    { role: "arp", part: { kind: "arp", pattern: "up" }, from: 2, sparkle: true, gain: 0.3 },
    { role: "bass", part: { kind: "bass", pattern: "root-whole" }, from: 2, gain: 0.8 },
    {
      role: "drums",
      part: {
        kind: "drums",
        main: { kick: "x.......x.......", rim: "....x.......x...", shaker: "..x...x...x...x." },
        night: { kick: "x...............", shaker: "..x...x...x...x." },
      },
      from: 2,
    },
    { role: "drums", part: { kind: "drums", main: { hat: "x.x.x.x.x.x.x.x.", clap: "........x......." } }, from: 3, gain: 0.5 },
    { role: "lead", part: { kind: "hook" }, from: 3, section: "B" },
  ],
  hook: HOOK,
  pickup: { role: "keys", notes: ". . . . . . . . Bb4 - - - Eb5 - F5 -" },
};
