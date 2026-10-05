import type { GainLike, NodeLike } from "../../audio/mixer";
import type { FilterLike, SampleBuffer, SynthOut } from "./out";

/** The low-pass by a dry day: wide open. */
export const OPEN_CUTOFF = 18000;
/** Full night takes the cutoff to this share, full rain to this one; together they multiply. */
const NIGHT_DARK = 0.35;
const RAIN_DARK = 0.3;
/** Reverb send by a dry day, and what night and rain each add at full. */
const DRY_SEND = 0.12;
const NIGHT_SEND = 0.18;
const RAIN_SEND = 0.2;
/** Under a stinger the songs drop to this: −6 dB. */
export const DUCK = 0.5;
/** Time constant (seconds) of a change of tone. */
const TONE_GLIDE = 0.5;
/** Length of the reverb's tail. */
export const REVERB_SECONDS = 2.2;

/** The low-pass cutoff (Hz) and reverb send for how dark (0–1) and how rainy (0–1) it is. */
export function toneFor(night: number, rain: number): { cutoff: number; send: number } {
  return { cutoff: OPEN_CUTOFF * NIGHT_DARK ** night * RAIN_DARK ** rain, send: DRY_SEND + NIGHT_SEND * night + RAIN_SEND * rain };
}

/** A stereo reverb tail: noise fading out over `seconds`. */
export function makeImpulse(ctx: SynthOut, seconds: number, random: () => number): SampleBuffer {
  const length = Math.round(ctx.sampleRate * seconds);
  const buffer = ctx.createBuffer(2, length, ctx.sampleRate);
  for (let channel = 0; channel < 2; channel++) {
    const data = buffer.getChannelData(channel);
    for (let i = 0; i < length; i++) data[i] = (random() * 2 - 1) * (1 - i / length) ** 3;
  }
  return buffer;
}

/**
 * The music's own desk: songs come in through `songs` (ducked under stingers), stingers through
 * `stingers`, and both go through a low-pass, dry and through a reverb, to the mixer's music bus.
 */
export class MusicBus {
  readonly songs: GainLike;
  readonly stingers: GainLike;
  private ctx: SynthOut;
  private filter: FilterLike;
  private send: GainLike;
  private tone = toneFor(0, 0);

  constructor(ctx: SynthOut, out: NodeLike, random: () => number = Math.random) {
    this.ctx = ctx;
    this.songs = ctx.createGain();
    this.stingers = ctx.createGain();
    this.filter = ctx.createBiquadFilter();
    this.filter.type = "lowpass";
    this.filter.Q.value = 0.5;
    this.filter.frequency.value = this.tone.cutoff;
    this.send = ctx.createGain();
    this.send.gain.value = this.tone.send;
    const reverb = ctx.createConvolver();
    reverb.buffer = makeImpulse(ctx, REVERB_SECONDS, random);
    this.songs.connect(this.filter);
    this.stingers.connect(this.filter);
    this.filter.connect(out);
    this.filter.connect(this.send);
    this.send.connect(reverb);
    reverb.connect(out);
  }

  /** Darker and wetter as night falls and rain sets in; a change under 3 % is let be. */
  setTone(night: number, rain: number): void {
    const next = toneFor(night, rain);
    if (Math.abs(next.cutoff / this.tone.cutoff - 1) < 0.03 && Math.abs(next.send - this.tone.send) < 0.01) return;
    this.tone = next;
    const t = this.ctx.currentTime;
    this.filter.frequency.setTargetAtTime(next.cutoff, t, TONE_GLIDE);
    this.send.gain.setTargetAtTime(next.send, t, TONE_GLIDE);
  }

  /** The songs 6 dB down from `at` for `seconds`, under a stinger. */
  duck(at: number, seconds: number): void {
    this.songs.gain.setTargetAtTime(DUCK, at, 0.03);
    this.songs.gain.setTargetAtTime(1, at + seconds, 0.25);
  }
}
