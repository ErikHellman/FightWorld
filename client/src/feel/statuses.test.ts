import { describe, expect, it } from "vitest";
import { FLAG } from "../ui/status";
import { STATUS_CUES, type StatusName, statusChanges, statusGlow, statusOpacity, statusesOf } from "./statuses";

describe("status cues", () => {
  it("has a cue for every status flag but death", () => {
    const flags = (Object.keys(FLAG) as (keyof typeof FLAG)[]).filter((f) => f !== "dead").sort();
    expect(Object.keys(STATUS_CUES).sort()).toEqual(flags);
  });

  it("shows something for every status, and no two alike", () => {
    const seen = new Set<string>();
    for (const [name, cue] of Object.entries(STATUS_CUES)) {
      expect(cue.glow !== null || cue.attach !== null || cue.emit !== null || cue.wobble || cue.opacity < 1, name).toBe(true);
      const look = JSON.stringify(cue);
      expect(seen.has(look), name).toBe(false);
      seen.add(look);
    }
  });

  it("matches the spec's looks", () => {
    expect(STATUS_CUES.stunned.attach).toBe("stars");
    expect(STATUS_CUES.staggered).toMatchObject({ attach: "sparks", wobble: true });
    expect(STATUS_CUES.rooted.attach).toBe("vines");
    expect(STATUS_CUES.slowed.emit?.fx).toBe("flake");
    expect(STATUS_CUES.blocking.attach).toBe("shield");
    expect(STATUS_CUES.enraged.glow?.pulse).toBeGreaterThan(0);
    expect(STATUS_CUES.regen.emit?.fx).toBe("mote");
    expect(STATUS_CUES.protected.emit?.fx).toBe("shimmer");
  });

  it("names the statuses a body carries, none for the dead", () => {
    expect(statusesOf(FLAG.stunned | FLAG.slowed).sort()).toEqual<StatusName[]>(["slowed", "stunned"]);
    expect(statusesOf(FLAG.dead | FLAG.stunned)).toEqual([]);
  });

  it("says which statuses came and went", () => {
    expect(statusChanges(FLAG.stunned | FLAG.rooted, FLAG.rooted | FLAG.blocking)).toEqual({ on: ["blocking"], off: ["stunned"] });
  });

  it("glows for the first glowing status, pulsing ones between 60% and 100% of their level", () => {
    expect(statusGlow(0, 0)).toBeNull();
    expect(statusGlow(FLAG.stunned, 0)).toBeNull();
    expect(statusGlow(FLAG.slowed, 3)).toEqual({ color: 0x7fc8ff, level: 0.35 });
    const levels = [0, 0.05, 0.1, 0.15, 0.2, 0.25].map((t) => statusGlow(FLAG.enraged | FLAG.slowed, t)!);
    for (const g of levels) {
      expect(g.color).toBe(0xff3b2f);
      expect(g.level).toBeGreaterThanOrEqual(0.45 * 0.6 - 1e-9);
      expect(g.level).toBeLessThanOrEqual(0.45 + 1e-9);
    }
  });

  it("makes a hidden body see-through, and nothing else", () => {
    expect(statusOpacity(FLAG.stealth | FLAG.regen)).toBe(0.4);
    expect(statusOpacity(FLAG.regen)).toBe(1);
  });
});
