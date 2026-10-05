// Music theory for the songs: note names, chords, scales and voicing. MIDI numbers throughout (C4 = 60).

const PITCH: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
const NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

const accidental = (sign: string | undefined) => (sign === "#" ? 1 : sign === "b" ? -1 : 0);

/** The MIDI number of a note name such as "C4" (60), "F#5" or "Bb3"; null for anything else. */
export function noteNumber(name: string): number | null {
  const m = /^([A-G])(#|b)?(\d)$/.exec(name);
  if (!m) return null;
  return 12 * (Number(m[3]) + 1) + PITCH[m[1]!]! + accidental(m[2]);
}

/** A MIDI number's name, with sharps: 78 is "F#5". */
export function noteName(midi: number): string {
  return `${NAMES[((midi % 12) + 12) % 12]}${Math.floor(midi / 12) - 1}`;
}

/** The pitch class (C = 0 … B = 11) of a note name without an octave, such as "F#" or "Bb"; null otherwise. */
export function pitchClass(name: string): number | null {
  const m = /^([A-G])(#|b)?$/.exec(name);
  if (!m) return null;
  return (PITCH[m[1]!]! + accidental(m[2]) + 12) % 12;
}

/** Hertz of a MIDI note, A4 = 440. */
export function frequency(midi: number): number {
  return 440 * 2 ** ((midi - 69) / 12);
}

export const SCALES = {
  major: [0, 2, 4, 5, 7, 9, 11],
  minor: [0, 2, 3, 5, 7, 8, 10],
  harmonicMinor: [0, 2, 3, 5, 7, 8, 11],
  dorian: [0, 2, 3, 5, 7, 9, 10],
  pentatonic: [0, 2, 4, 7, 9],
  minorPentatonic: [0, 3, 5, 7, 10],
} as const satisfies Record<string, readonly number[]>;

export type ScaleName = keyof typeof SCALES;

/** Whether `midi` is in `scale` on the key whose pitch class is `key`. */
export function inScale(midi: number, key: number, scale: ScaleName): boolean {
  return (SCALES[scale] as readonly number[]).includes((((midi - key) % 12) + 12) % 12);
}

const QUALITIES: Record<string, number[]> = {
  "": [0, 4, 7],
  m: [0, 3, 7],
  "7": [0, 4, 7, 10],
  maj7: [0, 4, 7, 11],
  m7: [0, 3, 7, 10],
  sus2: [0, 2, 7],
  sus4: [0, 5, 7],
  add9: [0, 4, 7, 14],
  dim: [0, 3, 6],
  "6": [0, 4, 7, 9],
};

/** A chord: its root's pitch class and its tones in semitones above the root. */
export interface Chord {
  root: number;
  tones: number[];
}

/** A chord symbol such as "Am", "Fmaj7", "Gsus4" or "Bb"; null for anything else. */
export function parseChord(symbol: string): Chord | null {
  const m = /^([A-G](?:#|b)?)(.*)$/.exec(symbol);
  if (!m || !Object.hasOwn(QUALITIES, m[2]!)) return null;
  const root = pitchClass(m[1]!);
  return root === null ? null : { root, tones: QUALITIES[m[2]!]! };
}

/** Pitch class `pc` at the pitch within [centre − 6, centre + 6). */
export function nearest(pc: number, centre: number): number {
  const low = centre - 6;
  return low + ((((pc - low) % 12) + 12) % 12);
}

/** A chord's notes in close position round `centre`, low to high; neighbouring chords voice-lead by themselves. */
export function voicing(chord: Chord, centre: number): number[] {
  return chord.tones.map((tone) => nearest((chord.root + tone) % 12, centre)).sort((a, b) => a - b);
}

/** Semitones that move C to pitch class `pc` the shorter way: −5 to +6. */
export function keyShift(pc: number): number {
  return ((pc + 5) % 12) - 5;
}
