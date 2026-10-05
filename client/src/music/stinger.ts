import type { NodeLike } from "../audio/mixer";
import { LEGATO, STEPS, parseHits, parseLine } from "./notes";
import type { DrumId, DrumPattern, InstrumentId, KitId, Song } from "./song";
import type { NoteSink } from "./synth/synth";
import { keyShift, pitchClass } from "./theory";

export type StingerKind = "levelUp" | "victory";

/** A short phrase over the music, written in C and played in the song's key and tempo. */
export interface Stinger {
  bars: number;
  lines: { inst: InstrumentId; notes: string; gain?: number }[];
  kit: KitId;
  /** One pattern a bar. */
  drums: DrumPattern[];
}

export const STINGERS: Record<StingerKind, Stinger> = {
  // Ta-ta-ta-taaa, up to a held chord.
  levelUp: {
    bars: 2,
    lines: [
      { inst: "bell", notes: "G4 . C5 . E5 . G5 - - - E5 . G5 - - - | C6 - - - - - - - - - - - - - - -" },
      { inst: "pluck", notes: "E4 . G4 . C5 . E5 - - - C5 . E5 - - - | G5 - - - - - - - - - - - - - - -", gain: 0.7 },
      { inst: "supersaw", notes: ". . . . . . . . . . . . . . . . | C4 - - - - - - - - - - - - - - -", gain: 0.6 },
      { inst: "supersaw", notes: ". . . . . . . . . . . . . . . . | E4 - - - - - - - - - - - - - - -", gain: 0.6 },
      { inst: "supersaw", notes: ". . . . . . . . . . . . . . . . | G4 - - - - - - - - - - - - - - -", gain: 0.6 },
      { inst: "bass", notes: "C3 . . . . . . . C3 . . . G2 . . . | C3 - - - - - - - . . . . . . . ." },
    ],
    kit: "pop",
    drums: [
      { kick: "x.......x...x...", snare: "............x.x." },
      { kick: "x...............", open: "x..............." },
    ],
  },
  // I, IV, V, I: the boss is down.
  victory: {
    bars: 2,
    lines: [
      { inst: "bell", notes: "C5 . E5 . G5 . C6 . F5 . A5 . C6 . F6 . | G5 . B5 . D6 . G6 . C6 - - - - - - -" },
      { inst: "pluck", notes: "C4 . E4 . G4 . C5 . F4 . A4 . C5 . F5 . | G4 . B4 . D5 . G5 . C5 - - - - - - -", gain: 0.7 },
      { inst: "supersaw", notes: "E4 - - - - - - - F4 - - - - - - - | D4 - - - - - - - E4 - - - - - - -", gain: 0.6 },
      { inst: "supersaw", notes: "G4 - - - - - - - A4 - - - - - - - | G4 - - - - - - - G4 - - - - - - -", gain: 0.6 },
      { inst: "bass", notes: "C3 - - - - - - - F2 - - - - - - - | G2 - - - - - - - C3 - - - - - - -" },
    ],
    kit: "pop",
    drums: [
      { kick: "x.......x.......", snare: "....x.......x..." },
      { kick: "x.......x.......", snare: "....x.x.........", open: "........x......." },
    ],
  },
};

/** Plays `stinger` from `at` in `song`'s key and tempo into `dest`; returns how many seconds it lasts. */
export function playStinger(stinger: Stinger, song: Song, at: number, synth: NoteSink, dest: NodeLike): number {
  const step = 60 / song.bpm / 4;
  const shift = keyShift(pitchClass(song.key) ?? 0);
  for (const line of stinger.lines) {
    for (const n of parseLine(line.notes).notes) {
      synth.note(line.inst, { midi: n.midi + shift, at: at + n.step * step, dur: n.steps * step * LEGATO, vel: line.gain ?? 1 }, dest);
    }
  }
  stinger.drums.forEach((pattern, bar) => {
    for (const [drum, steps] of Object.entries(pattern)) {
      for (const hit of parseHits(steps ?? "")) synth.drum(stinger.kit, drum as DrumId, at + (bar * STEPS + hit.step) * step, hit.accent ? 1 : 0.75, dest);
    }
  });
  return stinger.bars * STEPS * step;
}
