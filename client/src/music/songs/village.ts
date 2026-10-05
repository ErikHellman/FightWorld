import type { Song } from "../song";

const VERSE = [
  "A4 - . C5 . A4 G4 - F4 - . . C5 - . .",
  "E4 - . G4 . E4 D4 - C4 - . . . . . .",
  "F4 - . A4 . F4 E4 - D4 - . . A4 - . .",
  "Bb4 - . A4 . G4 F4 - G4 - - - . . . .",
].join(" | ");

const HOOK = [
  "D5 - D5 . C5 . D5 - F5 - . D5 - . C5 -",
  "E5 - E5 . D5 . E5 - G5 - . E5 - . D5 -",
  "C5 - C5 . A4 . C5 - E5 - . C5 - . A4 -",
  "D5 - - - . . F5 - E5 - D5 - C5 - . .",
].join(" | ");

/** Bubblegum pop: bright and bouncy, claps on two and four; the chorus walks the "royal road" (IV–V–iii–vi). */
export const village: Song = {
  name: "Village",
  bpm: 118,
  key: "F",
  scale: "major",
  sections: {
    A: { chords: "F C Dm Bb", bars: 8 },
    B: { chords: "Bb C Am Dm", bars: 8 },
  },
  day: { pad: "softPad", keys: "epiano", pluck: "pluck", lead: "lead", arp: "bell", bass: "bass", drums: "pop" },
  night: { pad: "softPad", keys: "epiano", pluck: "musicBox", lead: "flute", arp: "musicBox", bass: "subBass", drums: "soft" },
  layers: [
    { role: "pad", part: { kind: "chords", pattern: "sustain" }, from: 1, gain: 0.5 },
    { role: "keys", part: { kind: "chords", pattern: "stab-offbeat" }, from: 1, gain: 0.55 },
    { role: "pluck", part: { kind: "line", notes: VERSE }, from: 1, section: "A", gain: 0.8 },
    { role: "arp", part: { kind: "arp", pattern: "up", octave: 5 }, from: 2, sparkle: true, gain: 0.35 },
    { role: "bass", part: { kind: "bass", pattern: "octave-bounce" }, from: 2 },
    {
      role: "drums",
      part: {
        kind: "drums",
        main: { kick: "x...x...x...x...", clap: "....x.......x...", hat: "..x...x...x...x." },
        fill: { kick: "x...x...x...x.x.", clap: "....x.......xxxx", hat: "..x...x...x....." },
        night: { kick: "x.......x.......", clap: "........x.......", hat: "..x...x...x...x." },
      },
      from: 2,
    },
    { role: "drums", part: { kind: "drums", main: { open: "..x...x...x...x.", shaker: "x.x.x.x.x.x.x.x." } }, from: 3, gain: 0.6 },
    { role: "keys", part: { kind: "chords", pattern: "pulse-eighths" }, from: 3, section: "B", gain: 0.35 },
    { role: "lead", part: { kind: "hook" }, from: 3, section: "B" },
  ],
  hook: HOOK,
  pickup: { role: "pluck", notes: ". . . . . . . . . . C5 - D5 - E5 -", drums: { clap: "........x.x.xxxx" } },
};
