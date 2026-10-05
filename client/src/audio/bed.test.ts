import { describe, expect, it } from "vitest";
import { Bed, CROSSFADE } from "./bed";
import { FakeBuffer, FakeContext, type FakeGain, FakeNode } from "./fakeAudio";

function setup(duration = 10) {
  const ctx = new FakeContext();
  const bed = new Bed(ctx, new FakeNode(), () => new FakeBuffer(duration));
  return { ctx, bed };
}

describe("Bed", () => {
  it("starts nothing while the context is suspended or the level is zero", () => {
    const { ctx, bed } = setup();
    bed.update();
    expect(ctx.sources).toHaveLength(0);
    ctx.state = "suspended";
    bed.setLevel(1);
    bed.update();
    expect(ctx.sources).toHaveLength(0);
    ctx.state = "running";
    bed.update();
    expect(ctx.sources).toHaveLength(1);
  });

  it("fades each copy in and out, starting the next a crossfade before the last one ends", () => {
    const { ctx, bed } = setup(10);
    bed.setLevel(1);
    bed.update();
    const first = ctx.sources[0]!;
    expect(first.startedAt).toBe(0);
    expect(first.stoppedAt).toBe(10);
    const envelope = first.connections[0] as FakeGain;
    expect(envelope.gain.events).toEqual([
      ["set", 0, 0],
      ["ramp", 1, CROSSFADE],
      ["set", 1, 10 - CROSSFADE],
      ["ramp", 0, 10],
    ]);
    ctx.currentTime = 5;
    bed.update();
    expect(ctx.sources).toHaveLength(1);
    ctx.currentTime = 8.2;
    bed.update();
    expect(ctx.sources).toHaveLength(2);
    expect(ctx.sources[1]!.startedAt).toBe(10 - CROSSFADE);
  });

  it("glides to a new level", () => {
    const { ctx, bed } = setup();
    bed.setLevel(0.6);
    bed.update();
    const level = (ctx.sources[0]!.connections[0] as FakeGain).connections[0] as FakeGain;
    expect(level.gain.events.at(-1)?.slice(0, 2)).toEqual(["target", 0.6]);
  });

  it("starts no copies at level zero, and starts afresh when the level comes back", () => {
    const { ctx, bed } = setup(10);
    bed.setLevel(1);
    bed.update();
    bed.setLevel(0);
    ctx.currentTime = 9;
    bed.update();
    ctx.currentTime = 11;
    bed.update();
    expect(ctx.sources).toHaveLength(1);
    bed.setLevel(1);
    bed.update();
    expect(ctx.sources).toHaveLength(2);
    expect(ctx.sources[1]!.startedAt).toBe(11);
  });

  it("stops every copy when told", () => {
    const { ctx, bed } = setup(10);
    bed.setLevel(1);
    bed.update();
    ctx.currentTime = 8.6;
    bed.update();
    ctx.currentTime = 9;
    bed.stop();
    expect(ctx.sources.map((s) => s.stoppedAt)).toEqual([10, 10]);
    bed.update();
    expect(ctx.sources).toHaveLength(2);
  });
});
