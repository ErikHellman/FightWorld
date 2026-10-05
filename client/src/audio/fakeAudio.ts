// Stand-ins for the Web Audio nodes the mixer and beds use, for tests. Every scheduled change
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

  start(when = 0): void {
    this.startedAt = when;
  }

  stop(when = 0): void {
    this.stoppedAt = when;
  }

  /** What the browser does when the sound has played out. */
  end(): void {
    this.onended?.(new Event("ended"));
  }
}

export class FakeContext {
  currentTime = 0;
  state = "running";
  readonly destination = new FakeNode();
  /** Every source made, in order. */
  readonly sources: FakeSource[] = [];

  createGain(): FakeGain {
    return new FakeGain();
  }

  createStereoPanner(): FakePanner {
    return new FakePanner();
  }

  createBufferSource(): FakeSource {
    const source = new FakeSource();
    this.sources.push(source);
    return source;
  }
}
