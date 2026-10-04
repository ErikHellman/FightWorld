import { describe, expect, it } from "vitest";
import { logParts } from "./worldLog";

describe("logParts", () => {
  it("reads a kill as killer, verb, victim", () => {
    const killer = { name: "Ada", player: true };
    const victim = { name: "Skeleton Minion", player: false };
    expect(logParts({ type: "Kill", killer, victim })).toEqual([killer, " killed ", victim]);
  });
});
