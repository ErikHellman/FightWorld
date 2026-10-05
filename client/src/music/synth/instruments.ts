import type { NodeLike, ParamLike } from "../../audio/mixer";
import type { InstrumentId } from "../song";
import { frequency } from "../theory";
import type { FilterLike, ModulatorLike, OscillatorLike, SynthOut } from "./out";

/** One note: MIDI number, start (audio seconds), how long it is held (seconds), how hard (0 to 1). */
export interface NoteOn {
  midi: number;
  at: number;
  dur: number;
  vel: number;
}

/** Seconds to rise, time to fall toward `sustain` (a share of the peak), and to fade once let go. */
interface Envelope {
  attack: number;
  decay: number;
  sustain: number;
  release: number;
}

type Engine =
  /** A bright wave through a closing low-pass: plucked strings. `bright` is the filter's start, in multiples of the pitch. */
  | { kind: "pluck"; wave: OscillatorType; bright: number }
  /** Two-operator FM: a sine bent by another at `ratio` times its pitch, by `index`, which fades over `indexDecay`. */
  | { kind: "fm"; ratio: number; index: number; indexDecay: number }
  /** Detuned copies of `wave` (`spread` cents either side) through a low-pass. */
  | { kind: "saw"; wave: OscillatorType; voices: number; spread: number; cutoff: number }
  /** A filtered saw over a sine sub at the same pitch; `sub` 0 to 1 is how much sub. */
  | { kind: "bass"; sub: number; cutoff: number }
  /** A sine with vibrato (`vibrato` a share of the pitch, at `rate` Hz) and a breath of its octave. */
  | { kind: "flute"; vibrato: number; rate: number };

interface Preset {
  engine: Engine;
  env: Envelope;
  /** Peak level at full velocity, so the instruments sit together. */
  gain: number;
}

export const PRESETS: Record<InstrumentId, Preset> = {
  pluck: { engine: { kind: "pluck", wave: "sawtooth", bright: 6 }, env: { attack: 0.003, decay: 0.25, sustain: 0, release: 0.15 }, gain: 0.32 },
  uke: { engine: { kind: "pluck", wave: "triangle", bright: 9 }, env: { attack: 0.002, decay: 0.3, sustain: 0, release: 0.2 }, gain: 0.4 },
  pizz: { engine: { kind: "pluck", wave: "sawtooth", bright: 2.5 }, env: { attack: 0.004, decay: 0.09, sustain: 0, release: 0.08 }, gain: 0.4 },
  marimba: { engine: { kind: "fm", ratio: 4, index: 2.2, indexDecay: 0.03 }, env: { attack: 0.002, decay: 0.22, sustain: 0, release: 0.2 }, gain: 0.45 },
  bell: { engine: { kind: "fm", ratio: 3.5, index: 4, indexDecay: 0.5 }, env: { attack: 0.002, decay: 0.9, sustain: 0, release: 0.8 }, gain: 0.22 },
  musicBox: { engine: { kind: "fm", ratio: 5, index: 2, indexDecay: 0.08 }, env: { attack: 0.001, decay: 0.45, sustain: 0, release: 0.4 }, gain: 0.3 },
  epiano: { engine: { kind: "fm", ratio: 1, index: 1.6, indexDecay: 0.35 }, env: { attack: 0.004, decay: 1.2, sustain: 0.35, release: 0.3 }, gain: 0.3 },
  supersaw: { engine: { kind: "saw", wave: "sawtooth", voices: 3, spread: 14, cutoff: 3200 }, env: { attack: 0.06, decay: 0.8, sustain: 0.8, release: 0.5 }, gain: 0.12 },
  softPad: { engine: { kind: "saw", wave: "sawtooth", voices: 2, spread: 8, cutoff: 1300 }, env: { attack: 0.35, decay: 1.5, sustain: 0.85, release: 1 }, gain: 0.14 },
  lead: { engine: { kind: "saw", wave: "square", voices: 2, spread: 6, cutoff: 4200 }, env: { attack: 0.01, decay: 0.3, sustain: 0.7, release: 0.12 }, gain: 0.13 },
  bass: { engine: { kind: "bass", sub: 0.8, cutoff: 900 }, env: { attack: 0.004, decay: 0.25, sustain: 0.75, release: 0.06 }, gain: 0.32 },
  subBass: { engine: { kind: "bass", sub: 1, cutoff: 350 }, env: { attack: 0.01, decay: 0.4, sustain: 0.7, release: 0.08 }, gain: 0.4 },
  flute: { engine: { kind: "flute", vibrato: 0.006, rate: 5 }, env: { attack: 0.06, decay: 0.5, sustain: 0.85, release: 0.12 }, gain: 0.26 },
  whistle: { engine: { kind: "flute", vibrato: 0.01, rate: 6.5 }, env: { attack: 0.03, decay: 0.4, sustain: 0.8, release: 0.08 }, gain: 0.2 },
};

/** No filter opens past this. */
const MAX_CUTOFF = 16000;

/** When a note has died away: its hold (at least the attack) plus its release. */
export function noteEnd(inst: InstrumentId, at: number, dur: number): number {
  const { env } = PRESETS[inst];
  return at + Math.max(dur, env.attack) + env.release;
}

/** Shapes `p` for a note: up to `peak` over the attack, toward `sustain` × peak, then down after the hold. */
function shape(p: ParamLike, at: number, dur: number, peak: number, env: Envelope): void {
  const hold = at + Math.max(dur, env.attack);
  p.setValueAtTime(0, at);
  p.linearRampToValueAtTime(peak, at + env.attack);
  p.setTargetAtTime(peak * env.sustain, at + env.attack, env.decay / 3);
  p.setTargetAtTime(0, hold, env.release / 5);
}

/** Plays one note of `inst` into `dest`. Everything it makes lets go once the note has ended. */
export function playNote(ctx: SynthOut, dest: NodeLike, inst: InstrumentId, n: NoteOn): void {
  const { engine, env, gain } = PRESETS[inst];
  const end = noteEnd(inst, n.at, n.dur);
  const hz = frequency(n.midi);
  const nodes: NodeLike[] = [];
  const oscillators: OscillatorLike[] = [];
  const amp = ctx.createGain();
  shape(amp.gain, n.at, n.dur, gain * n.vel, env);
  amp.connect(dest);
  nodes.push(amp);
  const oscillator = (type: OscillatorType, pitch: number, detune = 0): OscillatorLike => {
    const o = ctx.createOscillator();
    o.type = type;
    o.frequency.value = pitch;
    o.detune.value = detune;
    oscillators.push(o);
    nodes.push(o);
    return o;
  };
  const lowpass = (cutoff: number): FilterLike => {
    const f = ctx.createBiquadFilter();
    f.type = "lowpass";
    f.frequency.value = cutoff;
    f.Q.value = 0.7;
    f.connect(amp);
    nodes.push(f);
    return f;
  };
  const level = (value: number): ModulatorLike => {
    const g = ctx.createGain();
    g.gain.value = value;
    nodes.push(g);
    return g;
  };
  switch (engine.kind) {
    case "pluck": {
      const open = Math.min(MAX_CUTOFF, hz * engine.bright);
      const filter = lowpass(open);
      filter.frequency.setValueAtTime(open, n.at);
      filter.frequency.setTargetAtTime(Math.min(MAX_CUTOFF, hz * 1.5), n.at, env.decay / 2);
      oscillator(engine.wave, hz).connect(filter);
      break;
    }
    case "fm": {
      const carrier = oscillator("sine", hz);
      const depth = level(0);
      const peak = hz * engine.ratio * engine.index;
      depth.gain.setValueAtTime(peak, n.at);
      depth.gain.setTargetAtTime(peak * 0.1, n.at, engine.indexDecay);
      oscillator("sine", hz * engine.ratio).connect(depth);
      depth.connect(carrier.frequency);
      carrier.connect(amp);
      break;
    }
    case "saw": {
      const filter = lowpass(engine.cutoff);
      for (let i = 0; i < engine.voices; i++) {
        const spread = engine.voices > 1 ? (i / (engine.voices - 1)) * 2 - 1 : 0;
        oscillator(engine.wave, hz, spread * engine.spread).connect(filter);
      }
      break;
    }
    case "bass": {
      const filter = lowpass(engine.cutoff);
      filter.frequency.setValueAtTime(engine.cutoff * 2.5, n.at);
      filter.frequency.setTargetAtTime(engine.cutoff, n.at, 0.06);
      const saw = level(1 - engine.sub * 0.7);
      oscillator("sawtooth", hz).connect(saw);
      saw.connect(filter);
      const sub = level(engine.sub);
      oscillator("sine", hz).connect(sub);
      sub.connect(amp);
      break;
    }
    case "flute": {
      const tone = oscillator("sine", hz);
      const vibrato = level(hz * engine.vibrato);
      oscillator("sine", engine.rate).connect(vibrato);
      vibrato.connect(tone.frequency);
      tone.connect(amp);
      const air = level(0.08);
      oscillator("triangle", hz * 2).connect(air);
      air.connect(amp);
      break;
    }
  }
  for (const o of oscillators) {
    o.start(n.at);
    o.stop(end);
  }
  oscillators[0]!.onended = () => {
    for (const node of nodes) node.disconnect();
  };
}
