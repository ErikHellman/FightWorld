import { describe, expect, it } from "vitest";
import { FakeContext, type FakeFilter, FakeGain } from "../audio/fakeAudio";
import { Conductor, type MusicState, START_DELAY } from "./conductor";
import { type Played, RecordingSink, TEST_SONGS } from "./fixtures";
import { TAIL } from "./player";
import { DUCK, MusicBus, toneFor } from "./synth/bus";

const state = (over: Partial<MusicState> = {}): MusicState => ({ area: "village", intensity: 1, boss: false, dead: false, night: 0, rain: 0, ...over });

function setup() {
  const ctx = new FakeContext();
  const sink = new RecordingSink();
  const bus = new MusicBus(ctx, new FakeGain(), () => 0.5);
  const conductor = new Conductor(ctx, sink, bus, TEST_SONGS);
  /** The output gain of the song a note was played by. */
  const outOf = (n: Played): FakeGain => {
    let node = n.dest as FakeGain;
    while (node.connections[0] !== bus.songs) node = node.connections[0] as FakeGain;
    return node;
  };
  return { sink, bus, conductor, outOf };
}

/** Wakes the conductor every 25 ms from `from` to `to` seconds. */
function run(conductor: Conductor, from: number, to: number): void {
  for (let now = from; now < to; now += 0.025) conductor.schedule(now, now + 0.1);
}

const rounded = (events: [string, number, number][]) => events.map(([kind, value, time]) => [kind, value, Number(time.toFixed(6))]);

describe("Conductor", () => {
  it("waits for a state, then starts the area's song with its pickup", () => {
    const { sink, conductor } = setup();
    run(conductor, 0, 1);
    expect(sink.notes).toHaveLength(0);
    conductor.set(state());
    run(conductor, 1, 1.05);
    expect(conductor.status(1.05)).toMatchObject({ song: "village", mode: "normal" });
    run(conductor, 1.05, 3);
    expect(sink.notes[0]!.at).toBeCloseTo(1 + START_DELAY + 1);
  });

  it("changes song on the old one's next bar line and crossfades over two seconds", () => {
    const { sink, conductor, outOf } = setup();
    conductor.set(state());
    run(conductor, 0, 3);
    conductor.set(state({ area: "farm" }));
    run(conductor, 3, 3.05);
    expect(conductor.status(3.05)?.song).toBe("farm");
    expect(conductor.songsPlaying).toBe(2);
    run(conductor, 3.05, 7.5);
    // The village song started at 0.1 with a 2 s pickup bar; its next bar line after 3 s is 4.1.
    // (Its own pickup was on the lead at 1.1; the farm's comes after the change.)
    const pickup = sink.notes.find((n) => n.inst === "lead" && n.at > 3)!;
    expect(pickup.at).toBeCloseTo(4.1 + 1);
    const farmOut = pickup.dest as FakeGain;
    expect(rounded(farmOut.gain.events.slice(0, 2))).toEqual([
      ["set", 0, 4.1],
      ["target", 1, 4.1],
    ]);
    const villageOut = outOf(sink.notes.find((n) => n.inst === "epiano")!);
    expect(rounded(villageOut.gain.events).at(-1)).toEqual(["target", 0, 4.1]);
    expect(sink.notes.filter((n) => outOf(n) === villageOut).every((n) => n.at < 4.1 + 2 + 1e-9)).toBe(true);
  });

  it("keeps to two songs however fast the cue changes", () => {
    const { conductor } = setup();
    conductor.set(state());
    run(conductor, 0, 3);
    let t = 3;
    for (const area of ["farm", "temple", "graveyard", "wilds"] as const) {
      conductor.set(state({ area }));
      run(conductor, t, t + 0.05);
      t += 0.05;
      expect(conductor.songsPlaying).toBeLessThanOrEqual(2);
    }
    expect(conductor.status(t)?.song).toBe("wilds");
  });

  it("plays the boss's song near a boss, the area's hook alone while dead, and the area's song with its pickup on rising", () => {
    const { sink, conductor } = setup();
    conductor.set(state());
    run(conductor, 0, 1);
    conductor.set(state({ boss: true }));
    run(conductor, 1, 1.05);
    expect(conductor.status(1.05)).toMatchObject({ song: "boss", mode: "normal" });
    conductor.set(state({ boss: true, dead: true }));
    run(conductor, 1.05, 1.1);
    expect(conductor.status(1.1)).toMatchObject({ song: "village", mode: "dead" });
    conductor.set(state());
    run(conductor, 1.1, 1.15);
    expect(conductor.status(1.15)).toMatchObject({ song: "village", mode: "normal" });
    expect(conductor.songsPlaying).toBeLessThanOrEqual(2);
    run(conductor, 1.15, 4);
    // Each was to start on the village song's bar line at 2.1; the boss and dead songs, never begun, were dropped.
    expect(sink.notes.some((n) => n.inst === "lead" && Math.abs(n.at - 3.1) < 1e-6)).toBe(true);
    expect(sink.notes.some((n) => n.inst === "musicBox")).toBe(false);
  });

  it("going back before a change has begun keeps the song playing instead of cutting it", () => {
    const { sink, conductor, outOf } = setup();
    conductor.set(state());
    run(conductor, 0, 3);
    conductor.set(state({ area: "tavern" }));
    run(conductor, 3, 3.05);
    conductor.set(state());
    run(conductor, 3.05, 6);
    expect(conductor.status(6)).toMatchObject({ song: "village", mode: "normal" });
    // No gap before the bar line at 4.1, where the village song comes round again; the tavern song never sounded.
    expect(sink.notes.some((n) => n.at > 3.1 && n.at < 4.1)).toBe(true);
    expect(new Set(sink.notes.map(outOf)).size).toBe(2);
  });

  it("rising brings the area's song on the next beat of the slow death tune, not its next bar", () => {
    const { sink, conductor } = setup();
    conductor.set(state({ dead: true }));
    run(conductor, 0, 4);
    expect(sink.notes.some((n) => n.inst === "musicBox")).toBe(true);
    conductor.set(state());
    run(conductor, 4, 7);
    // The death tune's beats fall every 60/72 s from 0.1; the first after 4 s is the fifth. The pickup's first note is 1 s in.
    expect(sink.notes.find((n) => n.inst === "lead")!.at).toBeCloseTo(0.1 + 5 * (60 / 72) + 1);
  });

  it("turns night on above 0.6 and off below 0.4, and rain the same", () => {
    const { conductor } = setup();
    const nights = [0.5, 0.65, 0.5, 0.35].map((night) => {
      conductor.set(state({ night }));
      return conductor.wish.night;
    });
    expect(nights).toEqual([false, true, true, false]);
    const rains = [0.5, 0.65, 0.5, 0.35].map((rain) => {
      conductor.set(state({ rain }));
      return conductor.wish.rainy;
    });
    expect(rains).toEqual([false, true, true, false]);
  });

  it("plays the level-up fanfare on the next beat, ducking the songs 6 dB under it", () => {
    const { sink, bus, conductor } = setup();
    conductor.set(state());
    run(conductor, 0, 1.3);
    conductor.stinger("levelUp");
    run(conductor, 1.3, 1.35);
    const bell = sink.notes.filter((n) => n.inst === "bell");
    expect(bell[0]!.at).toBeCloseTo(1.6);
    expect(bell[0]!.midi).toBe(67);
    expect(rounded((bus.songs as FakeGain).gain.events)).toEqual([
      ["target", DUCK, 1.6],
      ["target", 1, 5.6],
    ]);
  });

  it("on a victory plays the flourish on the next beat, then the area's song with its pickup", () => {
    const { sink, conductor } = setup();
    conductor.set(state({ boss: true }));
    run(conductor, 0, 3);
    conductor.stinger("victory");
    conductor.set(state());
    run(conductor, 3, 10);
    expect(sink.notes.find((n) => n.inst === "bell")!.at).toBeCloseTo(3.1);
    // The flourish lasts 4 s; the village song begins as it ends, its pickup's first note a beat-pair later.
    const lead = sink.notes.filter((n) => n.inst === "lead" && n.at > 3.1);
    expect(lead[0]!.at).toBeCloseTo(3.1 + 4 + 1);
    expect(conductor.status(10)).toMatchObject({ song: "village", mode: "normal" });
  });

  it("plays a second stinger after the first rather than over it, and only one level-up at a time", () => {
    const { sink, conductor } = setup();
    conductor.set(state({ boss: true }));
    run(conductor, 0, 3);
    conductor.stinger("levelUp");
    conductor.stinger("levelUp");
    conductor.stinger("victory");
    conductor.set(state());
    run(conductor, 3, 13);
    const bells = sink.notes.filter((n) => n.inst === "bell");
    // The fanfare on the next beat (3.1) lasts 4 s; the flourish waits for it; the village song follows the flourish.
    expect(bells.filter((n) => Math.abs(n.at - 3.1) < 1e-6)).toHaveLength(1);
    expect(bells.some((n) => Math.abs(n.at - 7.1) < 1e-6)).toBe(true);
    expect(sink.notes.find((n) => n.inst === "lead" && n.at > 7.1)!.at).toBeCloseTo(7.1 + 4 + 1);
  });

  it("a victory while dead keeps the hook going after the flourish", () => {
    const { sink, conductor } = setup();
    conductor.set(state({ dead: true }));
    run(conductor, 0, 3);
    conductor.stinger("victory");
    run(conductor, 3, 12);
    expect(conductor.status(12)).toMatchObject({ song: "village", mode: "dead" });
    expect(sink.notes.some((n) => n.inst === "musicBox" && n.at > 8)).toBe(true);
  });

  it("fades everything out on stop, and goes idle once it has rung out", () => {
    const { sink, conductor } = setup();
    conductor.set(state());
    run(conductor, 0, 3);
    conductor.stop(3);
    run(conductor, 3, 3 + 1 + TAIL + 0.1);
    expect(conductor.idle).toBe(true);
    expect(sink.notes.some((n) => n.at >= 4)).toBe(false);
  });

  it("turning the music off drops the songs; on again starts afresh with the pickup", () => {
    const { sink, conductor } = setup();
    conductor.set(state());
    run(conductor, 0, 3);
    conductor.silence(3);
    run(conductor, 10, 12);
    expect(sink.notes.some((n) => n.at > 3.1 && n.at < 10)).toBe(false);
    expect(sink.notes.some((n) => n.inst === "lead" && Math.abs(n.at - 11.1) < 1e-6)).toBe(true);
  });

  it("darkens and wets the music with night and rain", () => {
    const { bus, conductor } = setup();
    conductor.set(state({ night: 1, rain: 1 }));
    const filter = (bus.songs as FakeGain).connections[0] as FakeFilter;
    expect(filter.frequency.events.at(-1)?.[1]).toBeCloseTo(toneFor(1, 1).cutoff);
  });
});
