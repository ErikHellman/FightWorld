import { describe, expect, it } from "vitest";
import { tierNote } from "./talents";

describe("tierNote", () => {
  it("says when a tier opens, asks for a first pick, and points to the tavern", () => {
    expect(tierNote(10, 9, null, false)).toBe("Opens at level 10.");
    expect(tierNote(10, 10, null, false)).toBe("Choose one.");
    expect(tierNote(10, 12, "Might", false)).toBe("Change it in the tavern.");
    expect(tierNote(10, 12, "Might", true)).toBe("Choose again for free.");
  });
});
