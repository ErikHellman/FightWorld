import type { Song } from "../song";

const VERSE = [
  "B4 - - - D5 - - - B4 - A4 - G4 - - -",
  "E5 - - - D5 - C5 - B4 - - - . . . .",
  "G4 - B4 - E5 - - - D5 - B4 - G4 - - -",
  "F#4 - A4 - D5 - - - - - - - . . . .",
].join(" | ");

const TWINKLE = [". . . . . . . . . . . . B5 . D6 .", ". . . . . . . . . . . . G6 - - -"].join(" | ");

const HOOK = [
  "E5 . G5 . E5 . D5 - C5 - D5 - E5 - - -",
  "F#5 . A5 . F#5 . E5 - D5 - E5 - F#5 - - -",
  "D5 . F#5 . D5 . B4 - D5 - F#5 - B5 - - -",
  "G5 - - - F#5 - E5 - D5 - B4 - E5 - - -",
].join(" | ");

/** A breezy walk: a strummed ukulele, a whistled tune, bells like birdsong. */
export const meadow: Song = {
  name: "Meadow",
  bpm: 104,
  key: "G",
  scale: "major",
  sections: {
    A: { chords: "G Cadd9 Em D", bars: 8 },
    B: { chords: "C D Bm Em", bars: 8 },
  },
  day: { pad: "softPad", pluck: "uke", lead: "whistle", keys: "bell", arp: "marimba", bass: "subBass", drums: "soft" },
  night: { pad: "softPad", pluck: "pizz", lead: "flute", keys: "musicBox", arp: "musicBox", bass: "subBass", drums: "soft" },
  layers: [
    { role: "pluck", part: { kind: "chords", pattern: "strum" }, from: 1, gain: 0.55 },
    { role: "pad", part: { kind: "chords", pattern: "sustain", octave: 3 }, from: 1, gain: 0.35 },
    { role: "lead", part: { kind: "line", notes: VERSE }, from: 1, section: "A", gain: 0.8 },
    { role: "keys", part: { kind: "line", notes: TWINKLE }, from: 1, sparkle: true, gain: 0.5 },
    { role: "bass", part: { kind: "bass", pattern: "root-quarters" }, from: 2 },
    {
      role: "drums",
      part: {
        kind: "drums",
        main: { kick: "x.....x.x.......", rim: "....x.......x...", shaker: "x.x.x.x.x.x.x.x." },
        fill: { kick: "x.....x.x.......", rim: "....x.......x.xx", shaker: "x.x.x.x.x.x.x.x." },
        night: { kick: "x...............", rim: "........x.......", shaker: "x...x...x...x..." },
      },
      from: 2,
    },
    { role: "arp", part: { kind: "arp", pattern: "eighths" }, from: 2, sparkle: true, gain: 0.4 },
    { role: "drums", part: { kind: "drums", main: { clap: "....x.......x...", hat: "..x...x...x...x." } }, from: 3, gain: 0.6 },
    { role: "lead", part: { kind: "hook" }, from: 3, section: "B" },
  ],
  hook: HOOK,
  pickup: { role: "lead", notes: ". . . . . . . . D5 - - - G4 - A4 -", drums: { shaker: "x.x.x.x.x.x.x.x." } },
};
