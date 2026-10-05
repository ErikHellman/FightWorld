import type { Song } from "../song";

const FIGURE = ["D4 . A4 . F4 . A4 . C5 . A4 . F4 . A4 .", "B3 . G4 . D4 . G4 . B4 . G4 . D4 . G4 ."].join(" | ");

const VERSE = [
  "A4 - - - - - - - C5 - D5 - - - - -",
  "B4 - - - G4 - - - - - - - . . . .",
  "A4 - - - - - - - C5 - D5 - F5 - E5 -",
  "D5 - - - - - - - . . . . . . . .",
].join(" | ");

const HOOK = [
  "C5 - E5 - F5 - A5 - G5 - - - E5 - C5 -",
  "B4 - D5 - G5 - - - F5 - E5 - D5 - - -",
  "C5 - E5 - A5 - - - G5 - E5 - C5 - E5 -",
  "D5 - - - - - - - . . A4 - C5 - D5 -",
].join(" | ");

/** Mysterious, in D dorian: a marimba figure going round and round, a breathy flute. */
export const forestEdge: Song = {
  name: "Forest edge",
  bpm: 96,
  key: "D",
  scale: "dorian",
  sections: {
    A: { chords: "Dm7 G Dm7 G", bars: 8 },
    B: { chords: "Fmaj7 G Am7 Dm7", bars: 8 },
  },
  day: { pad: "softPad", keys: "marimba", lead: "flute", arp: "pizz", bass: "subBass", drums: "soft" },
  night: { pad: "softPad", keys: "musicBox", lead: "flute", arp: "marimba", bass: "subBass", drums: "soft" },
  layers: [
    { role: "pad", part: { kind: "chords", pattern: "sustain", octave: 3 }, from: 1, gain: 0.4 },
    { role: "keys", part: { kind: "line", notes: FIGURE }, from: 1, section: "A", gain: 0.6 },
    { role: "keys", part: { kind: "chords", pattern: "charleston" }, from: 1, section: "B", gain: 0.5 },
    { role: "lead", part: { kind: "line", notes: VERSE }, from: 1, section: "A", gain: 0.7 },
    { role: "bass", part: { kind: "bass", pattern: "root-quarters" }, from: 2 },
    { role: "arp", part: { kind: "arp", pattern: "up-down" }, from: 2, sparkle: true, gain: 0.3 },
    {
      role: "drums",
      part: {
        kind: "drums",
        main: { kick: "x.......x..x....", rim: "....x.......x...", shaker: "x.x.x.x.x.x.x.x." },
        night: { kick: "x..........x....", rim: "........x.......", shaker: "x...x...x...x..." },
      },
      from: 2,
    },
    { role: "drums", part: { kind: "drums", main: { hat: "..x...x...x...x.", clap: "....x.......x..." } }, from: 3, gain: 0.55 },
    { role: "lead", part: { kind: "hook" }, from: 3, section: "B" },
  ],
  hook: HOOK,
  pickup: { role: "lead", notes: ". . . . . . . . . . . . A4 - - -" },
};
