import { describe, expect, it } from "vitest";
import { FLAG, plateName, statusLabel } from "./status";

describe("statusLabel", () => {
  it("is empty when nothing is going on", () => {
    expect(statusLabel(0)).toBe("");
  });

  it("names each status a player needs to read", () => {
    expect(statusLabel(FLAG.stunned)).toBe("Stunned");
    expect(statusLabel(FLAG.protected)).toBe("Protected");
    expect(statusLabel(FLAG.blocking)).toBe("Blocking");
    expect(statusLabel(FLAG.enraged)).toBe("Enraged");
    expect(statusLabel(FLAG.rooted)).toBe("Rooted");
    expect(statusLabel(FLAG.slowed)).toBe("Slowed");
    expect(statusLabel(FLAG.staggered)).toBe("Staggered");
    expect(statusLabel(FLAG.regen)).toBe("Healing");
    expect(statusLabel(FLAG.stealth)).toBe("Hidden");
  });

  it("lists several, and nothing for the dead", () => {
    expect(statusLabel(FLAG.stunned | FLAG.enraged)).toBe("Stunned · Enraged");
    expect(statusLabel(FLAG.dead | FLAG.stunned)).toBe("");
  });
});

describe("plateName", () => {
  it("puts the level before the name", () => {
    expect(plateName("Skeleton Minion", 8)).toBe("Lv 8 Skeleton Minion");
    expect(plateName("Ada", 6)).toBe("Lv 6 Ada");
  });
});
