import type { NodeLike } from "../../audio/mixer";
import type { DrumId, KitId } from "../song";
import type { OscillatorLike, SampleBuffer, SampleSourceLike, SynthOut } from "./out";

/** A kit tunes the one set of drums: the kick's fall (Hz, time constant, seconds to ring), how bright the noise drums are, how long the snare rings, and how loud. */
interface Kit {
  kick: { from: number; to: number; drop: number; decay: number };
  tone: number;
  snare: number;
  gain: number;
}

export const KIT_DEFS: Record<KitId, Kit> = {
  pop: { kick: { from: 160, to: 48, drop: 0.035, decay: 0.42 }, tone: 1, snare: 0.16, gain: 0.9 },
  soft: { kick: { from: 120, to: 50, drop: 0.045, decay: 0.32 }, tone: 0.75, snare: 0.14, gain: 0.6 },
  brush: { kick: { from: 100, to: 48, drop: 0.05, decay: 0.3 }, tone: 0.55, snare: 0.32, gain: 0.55 },
  big: { kick: { from: 190, to: 42, drop: 0.03, decay: 0.6 }, tone: 1.15, snare: 0.18, gain: 1 },
};

/** Each drum's level before the kit and the velocity, so a kit sits together. */
const LEVELS: Record<DrumId, number> = { kick: 0.9, snare: 0.45, clap: 0.45, hat: 0.18, open: 0.16, shaker: 0.14, cowbell: 0.2, rim: 0.3 };

/** When a hit has rung out. */
export function drumEnd(kit: KitId, drum: DrumId, at: number): number {
  const k = KIT_DEFS[kit];
  const length: Record<DrumId, number> = { kick: k.kick.decay, snare: k.snare, clap: 0.25, hat: 0.07, open: 0.35, shaker: 0.12, cowbell: 0.3, rim: 0.06 };
  return at + length[drum];
}

/** `seconds` of white noise, for the snare, clap, hats, shaker and rim. */
export function makeNoise(ctx: SynthOut, random: () => number, seconds = 1): SampleBuffer {
  const length = Math.round(ctx.sampleRate * seconds);
  const buffer = ctx.createBuffer(1, length, ctx.sampleRate);
  const data = buffer.getChannelData(0);
  for (let i = 0; i < length; i++) data[i] = random() * 2 - 1;
  return buffer;
}

/** Plays one hit of `drum` from `kit` into `dest`. Everything it makes lets go once the hit has ended. */
export function playDrum(ctx: SynthOut, dest: NodeLike, noise: SampleBuffer, kit: KitId, drum: DrumId, at: number, vel: number, random: () => number = Math.random): void {
  const k = KIT_DEFS[kit];
  const end = drumEnd(kit, drum, at);
  const level = LEVELS[drum] * k.gain * vel;
  const nodes: NodeLike[] = [];
  const oscillators: OscillatorLike[] = [];
  const hisses: SampleSourceLike[] = [];
  const amp = ctx.createGain();
  amp.connect(dest);
  nodes.push(amp);
  const oscillator = (type: OscillatorType, hz: number): OscillatorLike => {
    const o = ctx.createOscillator();
    o.type = type;
    o.frequency.value = hz;
    oscillators.push(o);
    nodes.push(o);
    return o;
  };
  const filter = (type: BiquadFilterType, hz: number, q: number) => {
    const f = ctx.createBiquadFilter();
    f.type = type;
    f.frequency.value = hz;
    f.Q.value = q;
    nodes.push(f);
    return f;
  };
  const hiss = (type: BiquadFilterType, hz: number, q: number) => {
    const source = ctx.createBufferSource();
    source.buffer = noise;
    const f = filter(type, hz, q);
    source.connect(f);
    f.connect(amp);
    hisses.push(source);
    nodes.push(source);
  };
  /** Struck at full level, falling with time constant `tau`. */
  const decay = (tau: number) => {
    amp.gain.setValueAtTime(level, at);
    amp.gain.setTargetAtTime(0, at + 0.002, tau);
  };
  switch (drum) {
    case "kick": {
      const o = oscillator("sine", k.kick.from);
      o.frequency.setValueAtTime(k.kick.from, at);
      o.frequency.setTargetAtTime(k.kick.to, at, k.kick.drop);
      o.connect(amp);
      decay(k.kick.decay / 5);
      break;
    }
    case "snare":
      hiss("bandpass", 1800 * k.tone, 0.9);
      oscillator("triangle", 185).connect(amp);
      decay(k.snare / 5);
      break;
    case "clap":
      hiss("bandpass", 1100 * k.tone, 1.4);
      for (const t of [0, 0.011, 0.022]) {
        amp.gain.setValueAtTime(level, at + t);
        amp.gain.setTargetAtTime(level * 0.15, at + t + 0.001, 0.003);
      }
      amp.gain.setTargetAtTime(0, at + 0.024, 0.045);
      break;
    case "hat":
      hiss("highpass", 7000 * k.tone, 0.7);
      decay(0.012);
      break;
    case "open":
      hiss("highpass", 6000 * k.tone, 0.7);
      decay(0.07);
      break;
    case "shaker":
      hiss("bandpass", 5000 * k.tone, 1.2);
      amp.gain.setValueAtTime(0, at);
      amp.gain.linearRampToValueAtTime(level, at + 0.012);
      amp.gain.setTargetAtTime(0, at + 0.012, 0.022);
      break;
    case "cowbell": {
      const band = filter("bandpass", 900, 3);
      band.connect(amp);
      oscillator("square", 540).connect(band);
      oscillator("square", 800).connect(band);
      decay(0.06);
      break;
    }
    case "rim":
      oscillator("triangle", 1700).connect(amp);
      hiss("bandpass", 3000 * k.tone, 1);
      decay(0.009);
      break;
  }
  for (const o of oscillators) {
    o.start(at);
    o.stop(end);
  }
  for (const h of hisses) {
    h.start(at, random() * Math.max(0, noise.duration - 0.5));
    h.stop(end);
  }
  const first = oscillators[0] ?? hisses[0]!;
  first.onended = () => {
    for (const node of nodes) node.disconnect();
  };
}
