import type { Song } from "../song";

const VERSE = [
  "D5 - - - F5 - A5 - - - F5 - D5 - - -",
  "D5 - - - Bb4 - G4 - - - - - . . . .",
  "Eb5 - - - G5 - Bb5 - - - G5 - Eb5 - - -",
  "C5 - - - A4 - F4 - - - - - . . . .",
].join(" | ");

const HOOK = [
  "G5 - Bb5 - D6 - - - C6 - Bb5 - G5 - - -",
  "F5 - A5 - C6 - - - Bb5 - A5 - F5 - - -",
  "Eb5 - G5 - Bb5 - - - A5 - G5 - Eb5 - - -",
  "F5 - - - - - - - Eb5 - D5 - C5 - - -",
].join(" | ");

/** City pop and lo-fi keys: a warm room, a walking bass, brushes. The crowd sets how full it plays. */
export const tavern: Song = {
  name: "Tavern",
  bpm: 92,
  key: "Bb",
  scale: "major",
  swing: 0.35,
  sections: {
    A: { chords: "Bbmaj7 Gm7 Cm7 F7", bars: 8 },
    B: { chords: "Ebmaj7 Dm7 Cm7 F7", bars: 8 },
  },
  day: { keys: "epiano", pad: "softPad", bass: "subBass", lead: "bell", arp: "pluck", drums: "brush" },
  night: { keys: "epiano", pad: "softPad", bass: "subBass", lead: "flute", arp: "musicBox", drums: "brush" },
  layers: [
    { role: "keys", part: { kind: "chords", pattern: "charleston" }, from: 1, gain: 0.6 },
    { role: "pad", part: { kind: "chords", pattern: "sustain", octave: 3 }, from: 1, gain: 0.25 },
    { role: "bass", part: { kind: "bass", pattern: "walking" }, from: 2 },
    {
      role: "drums",
      part: {
        kind: "drums",
        main: { kick: "x.........x.....", snare: "....x.......x...", hat: "x.x.x.x.x.x.x.x." },
        night: { kick: "x...............", snare: "........x.......", hat: "x.x.x.x.x.x.x.x." },
      },
      from: 2,
    },
    { role: "arp", part: { kind: "arp", pattern: "eighths" }, from: 2, sparkle: true, gain: 0.3 },
    { role: "lead", part: { kind: "line", notes: VERSE }, from: 2, section: "A", gain: 0.7 },
    { role: "drums", part: { kind: "drums", main: { rim: "......x.......x.", shaker: "x.x.x.x.x.x.x.x." } }, from: 3, gain: 0.5 },
    { role: "lead", part: { kind: "hook" }, from: 3, section: "B" },
  ],
  hook: HOOK,
  pickup: { role: "keys", notes: ". . . . . . . . F4 - G4 - A4 - C5 -" },
};
