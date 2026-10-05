import type { ArpPattern, BassPattern, ChordPattern } from "./song";
import { type Chord, nearest, voicing } from "./theory";

/** A note of one bar: on `step` (0–15), `steps` long, at `vel` (0 to 1), `lag` steps late (a strum). */
export interface BarNote {
  step: number;
  steps: number;
  midi: number;
  vel: number;
  lag: number;
}

/** The MIDI number in the middle of octave `octave` (its F#): parts sit round it. */
export const centre = (octave: number) => 12 * (octave + 1) + 6;
/** A strum spreads a chord's notes this many steps apart. */
export const STRUM_LAG = 0.06;

const EIGHTHS = [0, 2, 4, 6, 8, 10, 12, 14];
const note = (step: number, steps: number, midi: number, vel = 1, lag = 0): BarNote => ({ step, steps, midi, vel, lag });

/** One bar of bass under `chord`, leading to `next`. */
export function bassBar(pattern: BassPattern, chord: Chord, next: Chord, octave = 2): BarNote[] {
  const root = nearest(chord.root, centre(octave));
  const third = root + chord.tones[1]!;
  const fifth = root + (chord.tones.find((t) => t === 6 || t === 7) ?? 7);
  switch (pattern) {
    case "root-whole":
      return [note(0, 16, root)];
    case "root-quarters":
      return [0, 4, 8, 12].map((s) => note(s, 3, root, s === 0 ? 1 : 0.85));
    case "root-eighths":
      return EIGHTHS.map((s) => note(s, 2, root, s % 4 === 0 ? 1 : 0.75));
    case "octave-bounce":
      return EIGHTHS.map((s) => (s % 4 === 0 ? note(s, 2, root) : note(s, 2, root + 12, 0.8)));
    case "root-fifth":
      return [note(0, 3, root), note(4, 3, fifth - 12, 0.85), note(8, 3, root, 0.95), note(12, 3, fifth - 12, 0.85)];
    case "walking": {
      const target = nearest(next.root, root);
      const approach = target === root ? fifth + 2 : target - 1;
      return [note(0, 4, root), note(4, 4, third, 0.85), note(8, 4, fifth, 0.9), note(12, 4, approach, 0.85)];
    }
    case "offbeat":
      return [2, 6, 10, 14].map((s) => note(s, 2, root));
    case "syncopated":
      return [note(0, 3, root), note(3, 3, root, 0.8), note(6, 4, root + 12, 0.85), note(10, 2, root, 0.8), note(12, 4, root, 0.9)];
  }
}

/** One bar of arpeggio over `chord`, through two octaves of its notes. */
export function arpBar(pattern: ArpPattern, chord: Chord, octave = 4): BarNote[] {
  const tones = voicing(chord, centre(octave));
  const run = [...tones, ...tones.map((t) => t + 12)];
  const top = tones[tones.length - 1]!;
  const sequences: Record<ArpPattern, { notes: number[]; every: number }> = {
    up: { notes: run, every: 1 },
    down: { notes: [...run].reverse(), every: 1 },
    "up-down": { notes: [...run, ...run.slice(1, -1).reverse()], every: 1 },
    eighths: { notes: run, every: 2 },
    alberti: { notes: [tones[0]!, top, tones[1]!, top], every: 2 },
  };
  const { notes, every } = sequences[pattern];
  const bar: BarNote[] = [];
  for (let i = 0; i * every < 16; i++) bar.push(note(i * every, every, notes[i % notes.length]!, i % (4 / every) === 0 ? 1 : 0.75));
  return bar;
}

const CHORD_HITS: Record<ChordPattern, [step: number, steps: number, vel: number][]> = {
  sustain: [[0, 16, 1]],
  halves: [
    [0, 8, 1],
    [8, 8, 0.85],
  ],
  quarters: [
    [0, 3, 1],
    [4, 3, 0.8],
    [8, 3, 0.9],
    [12, 3, 0.8],
  ],
  "stab-offbeat": [
    [2, 1, 1],
    [6, 1, 0.85],
    [10, 1, 1],
    [14, 1, 0.85],
  ],
  "pulse-eighths": EIGHTHS.map((s): [number, number, number] => [s, 1, s % 4 === 0 ? 1 : 0.7]),
  charleston: [
    [0, 3, 1],
    [6, 4, 0.9],
  ],
  strum: [
    [0, 4, 1],
    [4, 2, 0.75],
    [6, 4, 0.85],
    [10, 2, 0.75],
    [12, 2, 0.9],
    [14, 2, 0.75],
  ],
};

/** One bar of `chord` struck in `pattern`, every note of the chord on each hit. */
export function chordBar(pattern: ChordPattern, chord: Chord, octave = 4): BarNote[] {
  const tones = voicing(chord, centre(octave));
  const lag = pattern === "strum" ? STRUM_LAG : 0;
  return CHORD_HITS[pattern].flatMap(([step, steps, vel]) => tones.map((midi, i) => note(step, steps, midi, vel, i * lag)));
}
