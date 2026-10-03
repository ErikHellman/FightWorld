import { describe, expect, it } from "vitest";
import { FLAG, statusLabel } from "./status";

describe("statusLabel", () => {
  it("is empty when nothing is going on", () => {
    expect(statusLabel(0)).toBe("");
  });

  it("names each status a player needs to read", () => {
    expect(statusLabel(FLAG.stunned)).toBe("Stunned");
    expect(statusLabel(FLAG.protected)).toBe("Protected");
    expect(statusLabel(FLAG.blocking)).toBe("Blocking");
    expect(statusLabel(FLAG.enraged)).toBe("Enraged");
    expect(statusLabel(FLAG.hindered)).toBe("Slowed");
    expect(statusLabel(FLAG.stealth)).toBe("Hidden");
  });

  it("lists several, and nothing for the dead", () => {
    expect(statusLabel(FLAG.stunned | FLAG.enraged)).toBe("Stunned · Enraged");
    expect(statusLabel(FLAG.dead | FLAG.stunned)).toBe("");
  });
});
