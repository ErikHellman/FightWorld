import { describe, expect, it } from "vitest";
import { type FakeConvolver, FakeContext, type FakeFilter, FakeGain, reaches } from "../../audio/fakeAudio";
import { DUCK, MusicBus, OPEN_CUTOFF, REVERB_SECONDS, toneFor } from "./bus";

function setup() {
  const ctx = new FakeContext();
  const out = new FakeGain();
  const bus = new MusicBus(ctx, out, () => 0.5);
  const filter = (bus.songs as FakeGain).connections[0] as FakeFilter;
  return { ctx, out, bus, filter };
}

describe("MusicBus", () => {
  it("is open and nearly dry by day, darker and wetter at night and in rain", () => {
    const day = toneFor(0, 0);
    const night = toneFor(1, 0);
    const rain = toneFor(0, 1);
    const both = toneFor(1, 1);
    expect(day.cutoff).toBe(OPEN_CUTOFF);
    expect(night.cutoff).toBeLessThan(day.cutoff);
    expect(rain.cutoff).toBeLessThan(day.cutoff);
    expect(both.cutoff).toBeLessThan(Math.min(night.cutoff, rain.cutoff));
    expect(night.send).toBeGreaterThan(day.send);
    expect(both.send).toBeGreaterThan(Math.max(night.send, rain.send));
  });

  it("sends songs and stingers through the low-pass, dry and through the reverb, to the music bus", () => {
    const { ctx, out, bus, filter } = setup();
    expect(reaches(bus.songs, out)).toBe(true);
    expect(reaches(bus.stingers, out)).toBe(true);
    expect((bus.stingers as FakeGain).connections[0]).toBe(filter);
    expect(filter.connections).toContain(out);
    const send = filter.connections.find((c) => c !== out) as FakeGain;
    const reverb = send.connections[0] as FakeConvolver;
    expect(reverb.buffer?.getChannelData(1).length).toBe(Math.round(ctx.sampleRate * REVERB_SECONDS));
    expect(reverb.connections).toContain(out);
  });

  it("glides to a new tone, but lets tiny changes be", () => {
    const { bus, filter } = setup();
    bus.setTone(1, 0);
    expect(filter.frequency.events).toEqual([["target", toneFor(1, 0).cutoff, 0]]);
    bus.setTone(0.99, 0);
    expect(filter.frequency.events).toHaveLength(1);
  });

  it("ducks the songs 6 dB under a stinger and brings them back", () => {
    const { bus } = setup();
    bus.duck(2, 4);
    expect((bus.songs as FakeGain).gain.events).toEqual([
      ["target", DUCK, 2],
      ["target", 1, 6],
    ]);
  });
});
