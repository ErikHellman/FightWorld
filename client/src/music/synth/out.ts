import type { AudioOut, BufferLike, GainLike, NodeLike, ParamLike, SourceLike } from "../../audio/mixer";

// The parts of Web Audio the synth uses beyond the mixer's, so tests can stand in for the browser
// (audio/fakeAudio.ts). A real AudioContext fits.

/** A gain that can also drive a parameter, as an FM modulator or a vibrato does. */
export interface ModulatorLike extends GainLike {
  connect(destination: NodeLike | ParamLike): unknown;
}

export interface OscillatorLike extends NodeLike {
  type: OscillatorType;
  readonly frequency: ParamLike;
  readonly detune: ParamLike;
  onended: ((event: Event) => void) | null;
  start(when?: number): void;
  stop(when?: number): void;
}

export interface FilterLike extends NodeLike {
  type: BiquadFilterType;
  readonly frequency: ParamLike;
  readonly Q: ParamLike;
}

export interface SampleBuffer extends BufferLike {
  readonly length: number;
  getChannelData(channel: number): Float32Array;
}

/** A buffer source that can start part-way into its buffer. */
export interface SampleSourceLike extends SourceLike {
  start(when?: number, offset?: number): void;
}

export interface ConvolverLike extends NodeLike {
  buffer: SampleBuffer | null;
}

export interface SynthOut extends AudioOut {
  readonly sampleRate: number;
  createGain(): ModulatorLike;
  createBufferSource(): SampleSourceLike;
  createOscillator(): OscillatorLike;
  createBiquadFilter(): FilterLike;
  createConvolver(): ConvolverLike;
  createBuffer(channels: number, length: number, sampleRate: number): SampleBuffer;
}
