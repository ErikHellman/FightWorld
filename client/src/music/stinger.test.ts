import { describe, expect, it } from "vitest";
import { FakeGain } from "../audio/fakeAudio";
import { RecordingSink, TEST_SONG } from "./fixtures";
import { parseHits, parseLine } from "./notes";
import { STINGERS, playStinger } from "./stinger";

describe("stingers", () => {
  it("are well written: every line and drum bar as long as the stinger", () => {
    for (const stinger of Object.values(STINGERS)) {
      for (const line of stinger.lines) expect(parseLine(line.notes).bars).toBe(stinger.bars);
      expect(stinger.drums).toHaveLength(stinger.bars);
      for (const bar of stinger.drums) for (const steps of Object.values(bar)) expect(() => parseHits(steps ?? "")).not.toThrow();
    }
  });

  it("play in the song's key and tempo, and say how long they last", () => {
    const sink = new RecordingSink();
    const seconds = playStinger(STINGERS.levelUp, { ...TEST_SONG, key: "F" }, 10, sink, new FakeGain());
    expect(seconds).toBe(4);
    const bell = sink.notes.filter((n) => n.inst === "bell");
    expect(bell[0]).toMatchObject({ midi: 67 + 5, at: 10 });
    expect(bell[1]!.at).toBe(10.25);
    expect(sink.drums[0]!.at).toBe(10);
    expect(Math.max(...sink.drums.map((d) => d.at))).toBeLessThan(14);
  });

  it("move down rather than far up: G is a fourth below C", () => {
    const sink = new RecordingSink();
    playStinger(STINGERS.victory, { ...TEST_SONG, key: "G" }, 0, sink, new FakeGain());
    expect(sink.notes.find((n) => n.inst === "bell")!.midi).toBe(72 - 5);
  });
});
