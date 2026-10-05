import type { NodeLike } from "../../audio/mixer";
import type { DrumId, InstrumentId, KitId } from "../song";
import { drumEnd, makeNoise, playDrum } from "./drums";
import { type NoteOn, noteEnd, playNote } from "./instruments";
import type { SampleBuffer, SynthOut } from "./out";
import { VoicePool } from "./voices";

/** Where the song players send what they play. */
export interface NoteSink {
  /** Plays a note into `dest`; false when no voice is free for it. */
  note(inst: InstrumentId, n: NoteOn, dest: NodeLike): boolean;
  /** Plays a drum hit into `dest`; false when no voice is free for it. */
  drum(kit: KitId, drum: DrumId, at: number, vel: number, dest: NodeLike): boolean;
  /** Forgets notes over by `now`; returns how many still sound or are to come. */
  prune(now: number): number;
}

/** The instruments and drums, within the voice pool. */
export class Synth implements NoteSink {
  private ctx: SynthOut;
  private random: () => number;
  private voices: VoicePool;
  private noise: SampleBuffer;

  constructor(ctx: SynthOut, random: () => number = Math.random, voices = new VoicePool()) {
    this.ctx = ctx;
    this.random = random;
    this.voices = voices;
    this.noise = makeNoise(ctx, random);
  }

  note(inst: InstrumentId, n: NoteOn, dest: NodeLike): boolean {
    if (!this.voices.take(n.at, noteEnd(inst, n.at, n.dur))) return false;
    playNote(this.ctx, dest, inst, n);
    return true;
  }

  drum(kit: KitId, drum: DrumId, at: number, vel: number, dest: NodeLike): boolean {
    if (!this.voices.take(at, drumEnd(kit, drum, at))) return false;
    playDrum(this.ctx, dest, this.noise, kit, drum, at, vel, this.random);
    return true;
  }

  prune(now: number): number {
    return this.voices.prune(now);
  }
}
