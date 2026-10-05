import { describe, expect, it } from "vitest";
import { FrameStats, SLOW_FRAME_MS, statsText, statsWanted } from "./frameStats";

describe("FrameStats", () => {
  it("reads 60 frames a second from steady sixtieths", () => {
    const stats = new FrameStats();
    let now = 0;
    for (let i = 0; i < 120; i++) {
      now += 1000 / 60;
      stats.add(now, 1000 / 60);
    }
    const r = stats.read();
    expect(r.fps).toBeCloseTo(60, 5);
    expect(r.worstMs).toBeCloseTo(1000 / 60, 5);
    expect(r.slow).toBe(0);
  });

  it("keeps the worst frame for its window and counts slow frames for good", () => {
    const stats = new FrameStats(5000);
    stats.add(1000, 16);
    stats.add(1070, SLOW_FRAME_MS + 20);
    expect(stats.read().worstMs).toBe(SLOW_FRAME_MS + 20);
    expect(stats.read().slow).toBe(1);
    stats.add(7000, 16);
    expect(stats.read().worstMs).toBe(16);
    expect(stats.read().slow).toBe(1);
  });

  it("gives the frame time that 95 frames in 100 beat", () => {
    const stats = new FrameStats();
    for (let i = 0; i < 100; i++) stats.add(i * 10, i < 95 ? 10 : 40);
    expect(stats.read().p95Ms).toBe(10);
    expect(stats.read().worstMs).toBe(40);
  });

  it("does not count a hidden page's pause as a frame", () => {
    const stats = new FrameStats();
    stats.add(1000, 16);
    stats.add(9000, 8000);
    expect(stats.read().slow).toBe(0);
    expect(stats.read().worstMs).toBe(16);
  });

  it("reads nothing before the first frame", () => {
    expect(new FrameStats().read()).toEqual({ fps: 0, worstMs: 0, p95Ms: 0, slow: 0 });
  });
});

describe("statsWanted", () => {
  it("is off unless the address asks for it", () => {
    expect(statsWanted("")).toBe(false);
    expect(statsWanted("?debug")).toBe(false);
    expect(statsWanted("?stats")).toBe(true);
    expect(statsWanted("?x=1&stats=1")).toBe(true);
  });
});

describe("statsText", () => {
  it("puts frames on one line and draws on the next", () => {
    const text = statsText(
      { fps: 59.6, worstMs: 21.4, p95Ms: 17.2, slow: 2 },
      { calls: 312, triangles: 845_000, programs: 41, geometries: 210, textures: 55 },
    );
    expect(text).toBe(
      "60 fps · worst 21 ms · p95 17 ms · over 50 ms: 2\n312 draws · 845k triangles · 41 programs · 210 geometries · 55 textures",
    );
  });
});
