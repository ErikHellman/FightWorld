import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FakeContext, FakeGain } from "../audio/fakeAudio";
import type { MusicState } from "./conductor";
import { TEST_SONGS } from "./fixtures";
import { WAKE_MS, createMusic } from "./music";

const STATE: MusicState = { area: "village", intensity: 1, boss: false, dead: false, night: 0, rain: 0 };

/** Moves the audio clock and the timers on together, for `seconds`. */
function play(ctx: FakeContext, seconds: number): void {
  for (let t = 0; t < seconds; t += WAKE_MS / 1000) {
    ctx.currentTime += WAKE_MS / 1000;
    vi.advanceTimersByTime(WAKE_MS);
  }
}

describe("createMusic", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("schedules nothing until audio runs, then starts the song at once rather than catching up", () => {
    const ctx = new FakeContext();
    ctx.state = "suspended";
    const music = createMusic(ctx, new FakeGain(), TEST_SONGS);
    music.update(STATE);
    play(ctx, 60);
    expect(ctx.oscillators).toHaveLength(0);
    expect(music.status()).toBeNull();
    ctx.state = "running";
    const opened = ctx.currentTime;
    play(ctx, 2);
    expect(music.status()?.song).toBe("village");
    const starts = ctx.oscillators.map((o) => o.startedAt!);
    expect(starts.length).toBeGreaterThan(0);
    expect(Math.min(...starts)).toBeGreaterThanOrEqual(opened);
  });

  it("with the music off it schedules nothing, and back on it starts the song from its pickup", () => {
    const ctx = new FakeContext();
    const music = createMusic(ctx, new FakeGain(), TEST_SONGS);
    music.setEnabled(false);
    music.update(STATE);
    play(ctx, 3);
    expect(ctx.oscillators).toHaveLength(0);
    music.setEnabled(true);
    play(ctx, 2);
    expect(ctx.oscillators.length).toBeGreaterThan(0);
    expect(music.status()?.bar).toBe(1);
  });

  it("stops waking once the music has faded out after leaving the world", () => {
    const ctx = new FakeContext();
    const music = createMusic(ctx, new FakeGain(), TEST_SONGS);
    music.update(STATE);
    play(ctx, 1);
    expect(vi.getTimerCount()).toBe(1);
    music.stop();
    play(ctx, 3);
    expect(vi.getTimerCount()).toBe(0);
  });
});
