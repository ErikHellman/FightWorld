import type { Song } from "../song";

const VERSE = [
  "A4 . F#4 . A4 . D5 . . . A4 . F#4 . D4 .",
  "B4 . G4 . B4 . D5 . . . B4 . G4 . D4 .",
  "A4 . F#4 . A4 . D5 . E5 . F#5 . E5 . D5 .",
  "C#5 . A4 . E4 . A4 . . . . . . . . .",
].join(" | ");

const HOOK = [
  "D5 . D5 . B4 . D5 . G5 . . . F#5 . E5 .",
  "C#5 . C#5 . A4 . C#5 . E5 . . . D5 . C#5 .",
  "A4 . C#5 . F#5 . . . E5 . C#5 . A4 . . .",
  "B4 . D5 . F#5 . . . E5 . D5 . C#5 . B4 .",
].join(" | ");

/** A bouncy shuffle: a marimba tune over an oom-pah bass, cowbell once it gets going. */
export const farm: Song = {
  name: "Farm",
  bpm: 110,
  key: "D",
  scale: "major",
  swing: 0.6,
  sections: {
    A: { chords: "D G D A", bars: 8 },
    B: { chords: "G A F#m Bm", bars: 8 },
  },
  day: { pad: "softPad", keys: "pluck", lead: "marimba", arp: "bell", bass: "bass", drums: "pop" },
  night: { pad: "softPad", keys: "epiano", lead: "musicBox", arp: "musicBox", bass: "subBass", drums: "soft" },
  layers: [
    { role: "keys", part: { kind: "chords", pattern: "charleston" }, from: 1, gain: 0.5 },
    { role: "pad", part: { kind: "chords", pattern: "sustain" }, from: 1, gain: 0.3 },
    { role: "lead", part: { kind: "line", notes: VERSE }, from: 1, section: "A", gain: 0.85 },
    { role: "bass", part: { kind: "bass", pattern: "root-fifth" }, from: 2 },
    {
      role: "drums",
      part: {
        kind: "drums",
        main: { kick: "x.......x.......", snare: "....x.......x...", hat: "x.x.x.x.x.x.x.x." },
        fill: { kick: "x.......x.......", snare: "....x.......x.x.", hat: "x.x.x.x.x.x.x.x." },
        night: { kick: "x.......x.......", rim: "....x.......x...", hat: "x...x...x...x..." },
      },
      from: 2,
    },
    { role: "arp", part: { kind: "arp", pattern: "alberti", octave: 5 }, from: 2, sparkle: true, gain: 0.35 },
    { role: "drums", part: { kind: "drums", main: { cowbell: "x.....x.x.....x.", clap: "....x.......x..." } }, from: 3, gain: 0.7 },
    { role: "lead", part: { kind: "hook" }, from: 3, section: "B" },
  ],
  hook: HOOK,
  pickup: { role: "lead", notes: ". . . . . . . . A4 . B4 . C#5 . D5 .", drums: { cowbell: "........x.x.x.x." } },
};
