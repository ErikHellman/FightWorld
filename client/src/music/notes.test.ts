import { describe, expect, it } from "vitest";
import { parseHits, parseLine } from "./notes";

describe("note strings", () => {
  it("reads a line of 16 steps a bar, with holds, rests and ties over the bar line", () => {
    const line = parseLine("C5 - . E5 . . . . . . . . . . G5 - | - - . . . . . . . . . . . . . .");
    expect(line.bars).toBe(2);
    expect(line.notes).toEqual([
      { step: 0, steps: 2, midi: 72 },
      { step: 3, steps: 1, midi: 76 },
      { step: 14, steps: 4, midi: 79 },
    ]);
  });

  it("says what is wrong with a line", () => {
    expect(() => parseLine("C5 - .")).toThrow(/bar 1 has 3 steps/);
    expect(() => parseLine("")).toThrow(/bar 1 has 0 steps/);
    expect(() => parseLine("- . . . . . . . . . . . . . . .")).toThrow(/holds nothing/);
    expect(() => parseLine("H5 . . . . . . . . . . . . . . .")).toThrow(/"H5" is not a note/);
  });

  it("reads drum steps, accents and all", () => {
    expect(parseHits("x...X...........")).toEqual([
      { step: 0, accent: false },
      { step: 4, accent: true },
    ]);
    expect(() => parseHits("x...")).toThrow(/16/);
    expect(() => parseHits("x..o............")).toThrow(/"o"/);
  });
});
