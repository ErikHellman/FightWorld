import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { FLASH_SECONDS, consumeFreeze, flashLevel, isUpperBody, upperBodyAdditive } from "./reactions";

describe("isUpperBody", () => {
  it("keeps the spine, arms, hands and head and drops hips and legs", () => {
    // GLTFLoader strips the dots from KayKit bone names: "upperarm.l" arrives as "upperarml".
    for (const bone of ["spine", "chest", "head", "upperarml", "lowerarmr", "wristl", "handr", "handslotl"]) {
      expect(isUpperBody(`${bone}.quaternion`), bone).toBe(true);
    }
    for (const bone of ["hips", "root", "upperlegl", "lowerlegr", "footl", "toesr"]) {
      expect(isUpperBody(`${bone}.quaternion`), bone).toBe(false);
    }
  });
});

describe("upperBodyAdditive", () => {
  it("keeps only upper-body tracks and blends additively", () => {
    const q = new THREE.QuaternionKeyframeTrack("chest.quaternion", [0, 0.5], [0, 0, 0, 1, 0, 0.1, 0, 0.995]);
    const leg = new THREE.QuaternionKeyframeTrack("upperlegl.quaternion", [0, 0.5], [0, 0, 0, 1, 0.1, 0, 0, 0.995]);
    const hips = new THREE.VectorKeyframeTrack("hips.position", [0, 0.5], [0, 1, 0, 0, 0.9, 0]);
    const out = upperBodyAdditive(new THREE.AnimationClip("Hit_A", 0.5, [q, leg, hips]));
    expect(out.tracks.map((t) => t.name)).toEqual(["chest.quaternion"]);
    expect(out.blendMode).toBe(THREE.AdditiveAnimationBlendMode);
    // The first frame becomes the rest pose: no change at the start. (makeClipAdditive can yield -0.)
    const first = Array.from(out.tracks[0]!.values.slice(0, 4));
    [0, 0, 0, 1].forEach((expected, i) => {
      expect(Math.abs(first[i]! - expected)).toBeLessThan(1e-6);
    });
  });
});

describe("consumeFreeze", () => {
  it("holds the animation while frozen and plays the rest of the frame", () => {
    expect(consumeFreeze(0, 0.016)).toEqual({ frozen: 0, play: 0.016 });
    expect(consumeFreeze(0.05, 0.016)).toEqual({ frozen: 0.05 - 0.016, play: 0 });
    const end = consumeFreeze(0.01, 0.016);
    expect(end.frozen).toBe(0);
    expect(end.play).toBeCloseTo(0.006);
  });
});

describe("flashLevel", () => {
  it("fades from full to nothing over the flash", () => {
    expect(flashLevel(FLASH_SECONDS)).toBe(1);
    expect(flashLevel(FLASH_SECONDS / 2)).toBeCloseTo(0.5);
    expect(flashLevel(0)).toBe(0);
    expect(flashLevel(-1)).toBe(0);
  });
});
