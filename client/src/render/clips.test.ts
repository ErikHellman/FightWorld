import { describe, expect, it } from "vitest";
import { CONTACT, LARGE_ACTIONS, MAX_RATE, MEDIUM_ACTIONS, MIN_RATE, actionPace } from "./clips";

describe("action pacing", () => {
  it("lands the contact frame on the blow and ends the clip with the lock", () => {
    const pace = actionPace(1.0, 0.4, 0.25, 0.45);
    expect(pace.contactAt).toBeCloseTo(0.4);
    expect(pace.contactAt / pace.before).toBeCloseTo(0.25);
    expect(pace.contactAt / pace.before + (1.0 - pace.contactAt) / pace.after).toBeCloseTo(0.45);
  });

  it("plays a move with no wind-up evenly over its lock", () => {
    const pace = actionPace(1.0, 0.2, 0, 0.5);
    expect(pace.before).toBeCloseTo(2);
    expect(pace.after).toBeCloseTo(2);
  });

  it("plays evenly when the blow lands as the lock ends", () => {
    const pace = actionPace(1.0, 0.3, 0.25, 0.25);
    expect(pace.before).toBeCloseTo(4);
    expect(pace.after).toBeCloseTo(4);
  });

  it("keeps clips from blurring or crawling", () => {
    expect(actionPace(3, 0.5, 0.1, 0.2).before).toBe(MAX_RATE);
    expect(actionPace(0.2, 0.5, 1.0, 2.0).before).toBe(MIN_RATE);
  });

  it("knows where the blow lands in every action clip of both rigs", () => {
    for (const name of new Set([...Object.values(MEDIUM_ACTIONS), ...Object.values(LARGE_ACTIONS)])) {
      expect(CONTACT[name], name).toBeGreaterThan(0);
      expect(CONTACT[name], name).toBeLessThan(1);
    }
  });
});
