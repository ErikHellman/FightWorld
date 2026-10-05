import { describe, expect, it } from "vitest";
import type { Area } from "../protocol/Area";
import { FLAG } from "../ui/status";
import { skillCue } from "./cues";
import {
  INTERRUPTING,
  MIN_FILL_SECONDS,
  OWN_OUTLINE,
  RELEASE_FLASH_SECONDS,
  TELEGRAPH_RED,
  releaseFlash,
  telegraphFill,
  telegraphStyle,
} from "./telegraph";

const SLAM = skillCue({ type: "Monster", kind: "SkeletonGolem", special: true });
const SLASH = skillCue({ type: "Class", class: "Knight", slot: 0 });
const CIRCLE: Area = { type: "Circle", radius: 5 };

describe("telegraphStyle", () => {
  it("draws someone else's heavy move in red", () => {
    expect(telegraphStyle(SLAM, CIRCLE, 7, 1)).toEqual({ color: TELEGRAPH_RED, opacity: 0.85, outlineOnly: false });
  });

  it("outlines the player's own in faint white", () => {
    expect(telegraphStyle(SLAM, CIRCLE, 1, 1)).toEqual({ color: OWN_OUTLINE, opacity: 0.4, outlineOnly: true });
  });

  it("draws nothing for a basic attack or a move that covers no ground", () => {
    expect(telegraphStyle(SLASH, { type: "Arc", range: 3, half_angle: 1 }, 7, 1)).toBeNull();
    expect(telegraphStyle(SLAM, null, 7, 1)).toBeNull();
  });
});

describe("telegraphFill", () => {
  it("fills over the wind-up", () => {
    expect(telegraphFill(0, 0.8)).toBe(0);
    expect(telegraphFill(0.4, 0.8)).toBeCloseTo(0.5);
    expect(telegraphFill(2, 0.8)).toBe(1);
  });

  it("shows full at once for a wind-up too short to fill", () => {
    expect(telegraphFill(0, MIN_FILL_SECONDS / 2)).toBe(1);
  });
});

describe("releaseFlash", () => {
  it("fades from full to nothing", () => {
    expect(releaseFlash(0)).toBe(1);
    expect(releaseFlash(RELEASE_FLASH_SECONDS / 2)).toBeCloseTo(0.5);
    expect(releaseFlash(RELEASE_FLASH_SECONDS)).toBe(0);
  });
});

describe("INTERRUPTING", () => {
  it("is what cancels a move in progress on the server: stun, stagger and death", () => {
    expect(INTERRUPTING).toBe(FLAG.stunned | FLAG.staggered | FLAG.dead);
  });
});
