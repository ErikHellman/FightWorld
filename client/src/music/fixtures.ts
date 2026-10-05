import type { NodeLike } from "../audio/mixer";
import { type DrumId, type InstrumentId, type KitId, SONG_IDS, type Song, type SongId } from "./song";
import type { NoteOn } from "./synth/instruments";
import type { NoteSink } from "./synth/synth";

// For tests: a small song that uses every kind of part, and a sink that records what is played.

/** 120 bpm: a step is 0.125 s, a beat 0.5 s, a bar 2 s. Sections of 4 bars: one phrase each. */
export const TEST_SONG: Song = {
  name: "Test",
  bpm: 120,
  key: "C",
  scale: "major",
  sections: { A: { chords: "C G Am F", bars: 4 }, B: { chords: "F G", bars: 4 } },
  day: { pad: "softPad", keys: "epiano", arp: "pluck", bass: "bass", lead: "lead", drums: "pop" },
  night: { pad: "supersaw", keys: "epiano", arp: "bell", bass: "subBass", lead: "flute", drums: "soft" },
  layers: [
    { role: "pad", part: { kind: "chords", pattern: "sustain" }, from: 1 },
    { role: "arp", part: { kind: "arp", pattern: "eighths" }, from: 1, sparkle: true },
    { role: "bass", part: { kind: "bass", pattern: "root-quarters" }, from: 2 },
    {
      role: "drums",
      part: {
        kind: "drums",
        main: { kick: "x...x...x...x...", hat: "..x...x...x...x." },
        fill: { kick: "x.x.x.x.x.x.x.x." },
        night: { kick: "x..............." },
      },
      from: 2,
    },
    { role: "keys", part: { kind: "line", notes: "E5 - - - G5 - - - . . . . . . . ." }, from: 1, section: "A" },
    { role: "lead", part: { kind: "hook" }, from: 3, section: "B" },
  ],
  hook: "C6 - - - - - - - B5 - - - G5 - - - | A5 - - - - - - - . . . . . . . .",
  pickup: { role: "lead", notes: ". . . . . . . . G5 - A5 - B5 - - -", drums: { snare: "........x.x.xxxx" } },
};

/** Every song id with a copy of the test song. */
export const TEST_SONGS = Object.fromEntries(SONG_IDS.map((id) => [id, { ...TEST_SONG, name: id }])) as Record<SongId, Song>;

export interface Played extends NoteOn {
  inst: InstrumentId;
  dest: NodeLike;
}

export interface Struck {
  kit: KitId;
  drum: DrumId;
  at: number;
  vel: number;
  dest: NodeLike;
}

/** Plays nothing; lets every note in and remembers it. */
export class RecordingSink implements NoteSink {
  readonly notes: Played[] = [];
  readonly drums: Struck[] = [];

  note(inst: InstrumentId, n: NoteOn, dest: NodeLike): boolean {
    this.notes.push({ ...n, inst, dest });
    return true;
  }

  drum(kit: KitId, drum: DrumId, at: number, vel: number, dest: NodeLike): boolean {
    this.drums.push({ kit, drum, at, vel, dest });
    return true;
  }

  prune(): number {
    return 0;
  }
}
