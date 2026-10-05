import { describe, expect, it } from "vitest";
import { MAX_MUSIC_VOICES, VoicePool } from "./voices";

describe("VoicePool", () => {
  it("takes up to 64 voices at once, then skips a new note rather than cut one", () => {
    const pool = new VoicePool();
    for (let i = 0; i < MAX_MUSIC_VOICES; i++) expect(pool.take(0, 10)).toBe(true);
    expect(pool.take(5, 6)).toBe(false);
    expect(pool.busy(5)).toBe(64);
  });

  it("frees a voice when its note ends", () => {
    const pool = new VoicePool();
    for (let i = 0; i < MAX_MUSIC_VOICES; i++) pool.take(0, 1);
    expect(pool.take(0.5, 2)).toBe(false);
    expect(pool.take(1, 2)).toBe(true);
  });

  it("refuses a note that would overfill the pool later in its life", () => {
    const pool = new VoicePool(2);
    pool.take(1, 3);
    pool.take(1, 3);
    expect(pool.take(0, 2)).toBe(false);
    expect(pool.take(0, 1)).toBe(true);
  });

  it("forgets notes that are over, and counts the rest", () => {
    const pool = new VoicePool();
    pool.take(0, 1);
    pool.take(0, 5);
    pool.take(3, 4);
    expect(pool.prune(2)).toBe(2);
  });
});
