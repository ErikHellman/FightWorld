import { describe, expect, it } from "vitest";
import { MATCH_ANGLE, type Waiting, matchShot, volleyDirs } from "./ownShots";

const along = (angle: number) => ({ dirX: Math.sin(angle), dirZ: Math.cos(angle) });

describe("a volley's directions", () => {
  it("fires one shot straight ahead", () => {
    const [only] = volleyDirs(0.5, 1, 0.3);
    expect(only!.x).toBeCloseTo(Math.sin(0.5));
    expect(only!.z).toBeCloseTo(Math.cos(0.5));
  });

  it("fans evenly from -spread to +spread, as the server's Shots effect does", () => {
    const dirs = volleyDirs(0, 5, 0.44);
    expect(dirs).toHaveLength(5);
    expect(Math.atan2(dirs[0]!.x, dirs[0]!.z)).toBeCloseTo(-0.44);
    expect(Math.atan2(dirs[2]!.x, dirs[2]!.z)).toBeCloseTo(0);
    expect(Math.atan2(dirs[4]!.x, dirs[4]!.z)).toBeCloseTo(0.44);
  });
});

describe("handing a predicted shot to the server's", () => {
  const arrow = (angle: number, dropped = false): Waiting => ({ kind: "Arrow", ...along(angle), dropped });

  it("picks the waiting shot of the same kind closest in direction", () => {
    const waiting = [arrow(-0.35), arrow(0), arrow(0.35)];
    expect(matchShot(waiting, "Arrow", along(0.33).dirX, along(0.33).dirZ)).toBe(2);
    expect(matchShot(waiting, "Arrow", along(-0.02).dirX, along(-0.02).dirZ)).toBe(1);
  });

  it("claims nothing of another kind, too far off, or dropped", () => {
    expect(matchShot([arrow(0)], "Knife", 0, 1)).toBe(-1);
    expect(matchShot([arrow(0)], "Arrow", along(MATCH_ANGLE + 0.1).dirX, along(MATCH_ANGLE + 0.1).dirZ)).toBe(-1);
    expect(matchShot([arrow(0, true)], "Arrow", 0, 1)).toBe(-1);
    expect(matchShot([], "Arrow", 0, 1)).toBe(-1);
  });

  it("gives a tie to the oldest", () => {
    expect(matchShot([arrow(0), arrow(0)], "Arrow", 0, 1)).toBe(0);
  });
});
