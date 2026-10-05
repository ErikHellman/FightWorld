import type { Song } from "../song";

const VERSE = [
  "E5 . A5 . C6 . B5 . A5 . E5 . . . . .",
  "F5 . A5 . C6 . A5 . F5 . . . . . . .",
  "D5 . F5 . A5 . F5 . D5 . A4 . . . . .",
  "G#4 . B4 . E5 . G#5 . B5 - - - . . . .",
].join(" | ");

const HOOK = [
  "A5 - F5 - D5 - F5 . A5 . D6 - - - . .",
  "C6 - A5 - E5 - A5 . C6 . E6 - - - . .",
  "B5 - G#5 - E5 - G#5 . B5 . D6 - C6 - B5 -",
  "A5 - - - E5 - - - A4 - - - . . . .",
].join(" | ");

/** Spooky but cute: a music box and pizzicato, swung, in A minor with a sharp seventh. */
export const graveyard: Song = {
  name: "Graveyard",
  bpm: 100,
  key: "A",
  scale: "harmonicMinor",
  swing: 0.5,
  sections: {
    A: { chords: "Am F Dm E", bars: 8 },
    B: { chords: "Dm Am E Am", bars: 8 },
  },
  day: { pluck: "pizz", keys: "musicBox", pad: "softPad", lead: "musicBox", arp: "bell", bass: "subBass", drums: "soft" },
  night: { pluck: "pizz", keys: "musicBox", pad: "softPad", lead: "flute", arp: "musicBox", bass: "subBass", drums: "soft" },
  layers: [
    { role: "pluck", part: { kind: "chords", pattern: "quarters" }, from: 1, gain: 0.45 },
    { role: "keys", part: { kind: "line", notes: VERSE }, from: 1, section: "A", gain: 0.8 },
    { role: "pad", part: { kind: "chords", pattern: "sustain", octave: 3 }, from: 1, gain: 0.3 },
    { role: "bass", part: { kind: "bass", pattern: "walking" }, from: 2 },
    {
      role: "drums",
      part: {
        kind: "drums",
        main: { kick: "x.......x.......", rim: "....x.......x...", hat: "x.x.x.x.x.x.x.x." },
        fill: { kick: "x.......x.......", rim: "....x.......x.xx", hat: "x.x.x.x.x.x.x.x." },
        night: { kick: "x.......x.......", rim: "........x.......", hat: "x...x...x...x..." },
      },
      from: 2,
    },
    { role: "arp", part: { kind: "arp", pattern: "down", octave: 5 }, from: 2, sparkle: true, gain: 0.3 },
    { role: "drums", part: { kind: "drums", main: { clap: "....x.......x..x", shaker: "..x...x...x...x." } }, from: 3, gain: 0.6 },
    { role: "lead", part: { kind: "hook" }, from: 3, section: "B" },
  ],
  hook: HOOK,
  pickup: { role: "keys", notes: ". . . . . . . . E5 . D5 . C5 . B4 ." },
};
