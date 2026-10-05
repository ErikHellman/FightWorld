// Stand-ins for the Web Audio nodes the mixer, beds and music synth use, for tests. Every scheduled change
// takes effect at once and is logged, so a test can read both where a value ended and how it got there.

export class FakeParam {
  value: number;
  /** Every scheduled change, in order: [kind, value, time]. */
  readonly events: [string, number, number][] = [];

  constructor(value: number) {
    this.value = value;
  }

  setValueAtTime(value: number, time: number): void {
    this.events.push(["set", value, time]);
    this.value = value;
  }

  linearRampToValueAtTime(value: number, time: number): void {
    this.events.push(["ramp", value, time]);
    this.value = value;
  }

  setTargetAtTime(value: number, time: number): void {
    this.events.push(["target", value, time]);
    this.value = value;
  }

  /** Logged only: the fake has already applied every change. */
  cancelScheduledValues(time: number): void {
    this.events.push(["cancel", 0, time]);
  }
}

export class FakeNode {
  readonly connections: unknown[] = [];

  connect(destination: unknown): unknown {
    this.connections.push(destination);
    return destination;
  }

  disconnect(): void {
    this.connections.length = 0;
  }
}

export class FakeGain extends FakeNode {
  readonly gain = new FakeParam(1);
}

export class FakePanner extends FakeNode {
  readonly pan = new FakeParam(0);
}

export class FakeBuffer {
  constructor(readonly duration: number) {}
}

export class FakeSource extends FakeNode {
  buffer: FakeBuffer | null = null;
  readonly playbackRate = new FakeParam(1);
  onended: ((event: Event) => void) | null = null;
  startedAt: number | null = null;
  stoppedAt: number | null = null;
  /** Where in its buffer it started, in seconds. */
  offset: number | null = null;

  start(when = 0, offset = 0): void {
    this.startedAt = when;
    this.offset = offset;
  }

  stop(when = 0): void {
    this.stoppedAt = when;
  }

  /** What the browser does when the sound has played out. */
  end(): void {
    this.onended?.(new Event("ended"));
  }
}

export class FakeOscillator extends FakeNode {
  type: OscillatorType = "sine";
  readonly frequency = new FakeParam(440);
  readonly detune = new FakeParam(0);
  onended: ((event: Event) => void) | null = null;
  startedAt: number | null = null;
  stoppedAt: number | null = null;

  start(when = 0): void {
    this.startedAt = when;
  }

  stop(when = 0): void {
    this.stoppedAt = when;
  }

  /** What the browser does when it has stopped. */
  end(): void {
    this.onended?.(new Event("ended"));
  }
}

export class FakeFilter extends FakeNode {
  type: BiquadFilterType = "lowpass";
  readonly frequency = new FakeParam(350);
  readonly Q = new FakeParam(1);
}

export class FakeSampleBuffer extends FakeBuffer {
  private channels: Float32Array[];

  constructor(
    channels: number,
    readonly length: number,
    readonly sampleRate: number,
  ) {
    super(length / sampleRate);
    this.channels = Array.from({ length: channels }, () => new Float32Array(length));
  }

  getChannelData(channel: number): Float32Array {
    return this.channels[channel]!;
  }
}

export class FakeConvolver extends FakeNode {
  buffer: FakeSampleBuffer | null = null;
}

/** Whether sound from `from` reaches `to` along connections (a modulator's parameters are not followed). */
export function reaches(from: unknown, to: unknown): boolean {
  const seen = new Set<unknown>();
  const queue = [from];
  while (queue.length > 0) {
    const node = queue.shift();
    if (node === to) return true;
    if (!(node instanceof FakeNode) || seen.has(node)) continue;
    seen.add(node);
    queue.push(...node.connections);
  }
  return false;
}

export class FakeContext {
  currentTime = 0;
  state = "running";
  /** Low, so buffers made in tests stay small. */
  readonly sampleRate = 8000;
  readonly destination = new FakeNode();
  /** Every source, oscillator and gain made, in order. */
  readonly sources: FakeSource[] = [];
  readonly oscillators: FakeOscillator[] = [];
  readonly gains: FakeGain[] = [];

  createGain(): FakeGain {
    const gain = new FakeGain();
    this.gains.push(gain);
    return gain;
  }

  createStereoPanner(): FakePanner {
    return new FakePanner();
  }

  createBufferSource(): FakeSource {
    const source = new FakeSource();
    this.sources.push(source);
    return source;
  }

  createOscillator(): FakeOscillator {
    const oscillator = new FakeOscillator();
    this.oscillators.push(oscillator);
    return oscillator;
  }

  createBiquadFilter(): FakeFilter {
    return new FakeFilter();
  }

  createConvolver(): FakeConvolver {
    return new FakeConvolver();
  }

  createBuffer(channels: number, length: number, sampleRate: number): FakeSampleBuffer {
    return new FakeSampleBuffer(channels, length, sampleRate);
  }
}
