import { describe, expect, it } from "vitest";
import { TEST_SONG } from "./fixtures";
import { AREAS, SONG_IDS } from "./song";
import { SONGS } from "./songs";
import { validateSong } from "./validate";

describe("songs", () => {
  it("every area has a song, and the boss has one", () => {
    for (const id of [...AREAS, "boss"] as const) expect(SONGS[id], id).toBeDefined();
    expect(Object.keys(SONGS).sort()).toEqual([...SONG_IDS].sort());
  });

  it("every song is well written: palettes, step strings, notes, chords and bars", () => {
    for (const id of SONG_IDS) expect(validateSong(SONGS[id]), id).toEqual([]);
    expect(validateSong(TEST_SONG)).toEqual([]);
  });

  it("keeps the spec's tempos", () => {
    expect(Object.fromEntries(SONG_IDS.map((id) => [id, SONGS[id].bpm]))).toEqual({
      village: 118,
      meadow: 104,
      farm: 110,
      temple: 90,
      graveyard: 100,
      wilds: 124,
      forestEdge: 96,
      tavern: 92,
      boss: 140,
    });
  });

  it("every song builds with intensity: something calm, then drums and bass, then the hook", () => {
    for (const id of SONG_IDS) {
      const layers = SONGS[id].layers;
      expect(layers.some((l) => l.from === 1), id).toBe(true);
      expect(layers.some((l) => l.from === 2 && l.role === "drums"), id).toBe(true);
      expect(layers.some((l) => l.from === 2 && l.role === "bass"), id).toBe(true);
      expect(layers.some((l) => l.from === 3 && l.part.kind === "hook"), id).toBe(true);
    }
  });

  it("every song sounds different at night: another instrument somewhere", () => {
    for (const id of SONG_IDS) {
      const { day, night } = SONGS[id];
      const roles = Object.keys(day) as (keyof typeof day)[];
      expect(roles.some((role) => day[role] !== night[role]), id).toBe(true);
    }
  });
});
