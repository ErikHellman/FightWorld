import { describe, expect, it } from "vitest";
import { FakeContext, FakeGain } from "../audio/fakeAudio";
import { type Played, RecordingSink, TEST_SONG } from "./fixtures";
import { DEAD_TEMPO, type Mode, PUMP_DEPTH, SongPlayer, TAIL, type Wish } from "./player";
import type { Intensity, Song } from "./song";

const wish = (intensity: Intensity, night = false, rainy = false): Wish => ({ intensity, night, rainy });

function setup(opts: { song?: Song; mode?: Mode; pickup?: boolean; start?: Wish } = {}) {
  const ctx = new FakeContext();
  const sink = new RecordingSink();
  const player = new SongPlayer(ctx, sink, new FakeGain(), "village", opts.song ?? TEST_SONG, opts.mode ?? "normal", 0, opts.start ?? wish(1), opts.pickup ?? false);
  return { sink, player };
}

/** Wakes the player every 25 ms from `from` to `to` seconds, as the scheduler does. */
function run(player: SongPlayer, w: Wish, from: number, to: number): void {
  for (let now = from; now < to; now += 0.025) player.schedule(now, now + 0.1, w);
}

const between = (notes: Played[], from: number, to: number) => notes.filter((n) => n.at >= from - 1e-9 && n.at < to - 1e-9);
const instruments = (notes: Played[]) => new Set(notes.map((n) => n.inst));

describe("SongPlayer", () => {
  it("opens with the pickup, then plays section A from its first bar", () => {
    const { sink, player } = setup({ pickup: true });
    run(player, wish(1), 0, 3.9);
    expect(between(sink.notes, 0, 2).map((n) => [n.inst, n.midi, n.at])).toEqual([
      ["lead", 79, 1],
      ["lead", 81, 1.25],
      ["lead", 83, 1.5],
    ]);
    expect(sink.drums.filter((d) => d.at < 2).map((d) => d.drum)).toEqual(["snare", "snare", "snare", "snare", "snare", "snare"]);
    const pad = between(sink.notes, 2, 4).filter((n) => n.inst === "softPad");
    expect(pad.map((n) => n.midi)).toEqual([60, 64, 67]);
    expect(pad.every((n) => n.at === 2)).toBe(true);
  });

  it("never schedules a step twice, however the wakes fall", () => {
    const a = setup();
    let now = 0;
    let until = 0;
    for (let i = 0; now < 20; i++) {
      until = now + 0.1;
      a.player.schedule(now, until, wish(2));
      now += 0.004 + (i % 7) * 0.011;
    }
    const b = setup();
    b.player.schedule(0, until, wish(2));
    const key = (n: Played) => `${n.inst} ${n.midi} ${n.at.toFixed(6)}`;
    const keys = a.sink.notes.map(key);
    expect(new Set(keys).size).toBe(keys.length);
    expect(keys.sort()).toEqual(b.sink.notes.map(key).sort());
    expect(a.sink.drums.length).toBe(b.sink.drums.length);
  });

  it("skips what a late wake missed instead of playing it late", () => {
    const { sink, player } = setup();
    player.schedule(0, 0.1, wish(1));
    const before = sink.notes.length;
    player.schedule(30, 30.1, wish(1));
    const after = sink.notes.slice(before);
    expect(after.length).toBeGreaterThan(0);
    expect(after.every((n) => n.at >= 30 - 0.02)).toBe(true);
  });

  it("swings the off-beats", () => {
    const { player } = setup({ song: { ...TEST_SONG, swing: 1 } });
    expect(player.stepTime(1)).toBeCloseTo((1 + 1 / 3) * 0.125);
    expect(player.stepTime(2)).toBeCloseTo((2 + 2 / 3) * 0.125);
    expect(player.stepTime(3)).toBeCloseTo((3 + 1 / 3) * 0.125);
    expect(player.stepTime(4)).toBeCloseTo(4 * 0.125);
  });

  it("plays the soft layers when calm, and everything with the hook in section B in a fight", () => {
    const calm = setup();
    run(calm.player, wish(1), 0, 7.9);
    expect(instruments(calm.sink.notes)).toEqual(new Set(["softPad", "pluck", "epiano"]));
    expect(calm.sink.drums).toHaveLength(0);

    const fight = setup({ start: wish(3) });
    run(fight.player, wish(3), 0, 7.9);
    expect(instruments(fight.sink.notes)).toEqual(new Set(["softPad", "pluck", "bass", "lead"]));
    expect(fight.sink.drums.length).toBeGreaterThan(0);
    expect(fight.sink.notes.filter((n) => n.inst === "lead").map((n) => n.midi)).toEqual([84, 83, 79, 81, 84, 83, 79, 81]);
    expect(fight.sink.notes.filter((n) => n.inst === "softPad").slice(0, 3).map((n) => n.midi)).toEqual([60, 65, 69]);
  });

  it("brings a layer in over one bar, from the next bar line", () => {
    const { sink, player } = setup();
    run(player, wish(1), 0, 2.5);
    run(player, wish(2), 2.5, 5.9);
    const bass = sink.notes.filter((n) => n.inst === "bass");
    expect(bass[0]!.at).toBe(4);
    expect((bass[0]!.dest as FakeGain).gain.events).toEqual([
      ["set", 0, 4],
      ["ramp", 1, 6],
    ]);
  });

  it("comes down one level a bar", () => {
    const { player } = setup({ start: wish(3) });
    run(player, wish(3), 0, 1.9);
    run(player, wish(1), 1.9, 2.05);
    expect(player.status().intensity).toBe(2);
    run(player, wish(1), 2.05, 4.05);
    expect(player.status().intensity).toBe(1);
  });

  it("changes section only on a phrase", () => {
    const { sink, player } = setup();
    run(player, wish(1), 0, 2.5);
    run(player, wish(3), 2.5, 7.9);
    expect(player.status()).toMatchObject({ section: "A", intensity: 3 });
    expect(sink.notes.some((n) => n.inst === "lead")).toBe(false);
    run(player, wish(3), 7.9, 8.1);
    expect(player.status()).toMatchObject({ section: "B", bar: 1 });
    expect(sink.notes.find((n) => n.inst === "lead")?.at).toBe(8);
  });

  it("night swaps the palette, halves the drums and drops the sparkle, from the next phrase", () => {
    const { sink, player } = setup({ start: wish(2) });
    run(player, wish(2), 0, 2.5);
    run(player, wish(2, true), 2.5, 11.9);
    expect(instruments(between(sink.notes, 2, 8)).has("softPad")).toBe(true);
    // The arpeggio is a sparkle: it fades over the first night bar, on the night's bell, then stops.
    expect(instruments(between(sink.notes, 8, 10))).toEqual(new Set(["supersaw", "bell", "subBass", "epiano"]));
    expect(instruments(between(sink.notes, 10, 12))).toEqual(new Set(["supersaw", "subBass", "epiano"]));
    expect(sink.drums.filter((d) => d.at >= 8 && d.at < 10).map((d) => [d.kit, d.drum, d.at])).toEqual([["soft", "kick", 8]]);
  });

  it("rain drops the sparkle from the next bar", () => {
    const { sink, player } = setup();
    run(player, wish(1), 0, 1);
    run(player, wish(1, false, true), 1, 5.9);
    const arp = sink.notes.filter((n) => n.inst === "pluck");
    expect(arp.some((n) => n.at >= 2 && n.at < 4)).toBe(true);
    expect(arp.some((n) => n.at >= 4)).toBe(false);
    expect((arp[0]!.dest as FakeGain).gain.events).toEqual([
      ["set", 1, 2],
      ["ramp", 0, 4],
    ]);
  });

  it("dead: only the hook, on the music box, at 60% tempo, without the pickup", () => {
    const { sink, player } = setup({ mode: "dead", pickup: true, start: wish(3) });
    run(player, wish(3), 0, 12);
    expect(instruments(sink.notes)).toEqual(new Set(["musicBox"]));
    expect(sink.drums).toHaveLength(0);
    const step = 60 / (120 * DEAD_TEMPO) / 4;
    const first = sink.notes.slice(0, 4);
    expect(first.map((n) => n.midi)).toEqual([84, 83, 79, 81]);
    first.forEach((n, i) => expect(n.at).toBeCloseTo([0, 8, 12, 16][i]! * step));
  });

  it("pumps the pad and bass on each kick at the fight level, and not below it", () => {
    const fight = setup({ start: wish(3) });
    run(fight.player, wish(3), 0, 1.9);
    const pump = (fight.sink.notes.find((n) => n.inst === "softPad")!.dest as FakeGain).connections[0] as FakeGain;
    expect(pump.gain.events.slice(0, 2)).toEqual([
      ["target", PUMP_DEPTH, 0],
      ["target", 1, 0.06],
    ]);
    const danger = setup({ start: wish(2) });
    run(danger.player, wish(2), 0, 1.9);
    const calmPump = (danger.sink.notes.find((n) => n.inst === "softPad")!.dest as FakeGain).connections[0] as FakeGain;
    expect(calmPump.gain.events).toHaveLength(0);
  });

  it("plays the fill on the last bar of each phrase", () => {
    const { sink, player } = setup({ start: wish(2) });
    run(player, wish(2), 0, 7.9);
    const kicks = (from: number) => sink.drums.filter((d) => d.drum === "kick" && d.at >= from && d.at < from + 2).length;
    expect([kicks(0), kicks(2), kicks(4), kicks(6)]).toEqual([4, 4, 4, 8]);
  });

  it("fades out, then stops scheduling, and is over once its tail has rung", () => {
    const { sink, player } = setup();
    player.fadeOut(3, 2);
    run(player, wish(1), 0, 10);
    expect(sink.notes.some((n) => n.at >= 5)).toBe(false);
    expect((player.out as FakeGain).gain.events).toContainEqual(["target", 0, 3]);
    expect(player.endsAt).toBe(5);
    expect(player.over(5 + TAIL - 0.01)).toBe(false);
    expect(player.over(5 + TAIL)).toBe(true);
  });

  it("drops a song whose fade comes before it has begun, so it never sounds", () => {
    const ctx = new FakeContext();
    const sink = new RecordingSink();
    const player = new SongPlayer(ctx, sink, new FakeGain(), "village", TEST_SONG, "normal", 5, wish(1), true);
    player.fadeIn(5, 2);
    player.fadeOut(3, 2);
    run(player, wish(1), 0, 10);
    expect(sink.notes).toHaveLength(0);
    expect(player.endsAt).toBe(3);
    expect((player.out as FakeGain).gain.events.slice(-2)).toEqual([
      ["cancel", 0, 3],
      ["set", 0, 3],
    ]);
  });

  it("knows its next bar line and beat", () => {
    const { player } = setup();
    expect(player.barAfter(2.5)).toBe(4);
    expect(player.barAfter(4)).toBe(4);
    expect(player.beatAfter(2.1)).toBe(2.5);
  });
});
