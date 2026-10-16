import { describe, expect, it } from "vitest";
import { mayFight, shelterNotice } from "./pvp";

const PUBLIC = { min_level: 5, max_gap: 10 };
const OPEN = { min_level: 1, max_gap: 4294967295 };

describe("PvP rules", () => {
  it("match the server's", () => {
    expect(mayFight(PUBLIC, 4, 5)).toBe(false);
    expect(mayFight(PUBLIC, 5, 15)).toBe(true);
    expect(mayFight(PUBLIC, 5, 16)).toBe(false);
    expect(mayFight(OPEN, 1, 30)).toBe(true);
  });

  it("are told on joining and when a newcomer outgrows the shelter", () => {
    expect(shelterNotice(PUBLIC, 1, null)).toContain("until level 5");
    expect(shelterNotice(PUBLIC, 9, null)).toContain("anywhere but the tavern");
    expect(shelterNotice(PUBLIC, 5, 4)).toContain("You are level 5");
    expect(shelterNotice(PUBLIC, 6, 5)).toBeNull();
    expect(shelterNotice(OPEN, 1, null)).toBeNull();
  });
});
