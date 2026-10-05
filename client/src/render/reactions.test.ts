import * as THREE from "three";
import { describe, expect, it } from "vitest";
import {
  FLASH_SECONDS,
  consumeFreeze,
  emissiveFor,
  flashLevel,
  isUpperBody,
  sameGlow,
  showEmissive,
  upperBodyAdditive,
  CORPSE_SECONDS,
  DISSOLVE_AFTER,
  DISSOLVE_SECONDS,
  SINK_AFTER,
  SINK_DEPTH,
  SINK_SECONDS,
  STANDING,
  WOBBLE,
  afterDeath,
  wobbleAt,
} from "./reactions";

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

describe("showEmissive", () => {
  const glow = { emissive: new THREE.Color(1, 1, 1), emissiveIntensity: 1.5 };
  const dull = { emissive: new THREE.Color(0, 0, 0), emissiveIntensity: 1 };
  const fresh = () => ({ emissive: new THREE.Color(), emissiveIntensity: 0 });

  it("shows the flash colour at the flash level while it runs", () => {
    const out = fresh();
    showEmissive(out, dull, 0xff0000, 0.5);
    expect(out.emissive.getHex()).toBe(0xff0000);
    expect(out.emissiveIntensity).toBe(0.5);
  });

  it("gives a glowing material its own colour and intensity back when the flash ends", () => {
    const out = fresh();
    showEmissive(out, glow, 0xff0000, 1);
    expect(out.emissive.getHex()).toBe(0xff0000);
    showEmissive(out, glow, 0xff0000, 0);
    expect(out.emissive.equals(glow.emissive)).toBe(true);
    expect(out.emissiveIntensity).toBe(1.5);
  });

  it("leaves nothing behind after a blocked (grey) flash", () => {
    const out = fresh();
    showEmissive(out, dull, 0x888888, 1);
    expect(out.emissive.getHex()).toBe(0x888888);
    showEmissive(out, dull, 0x888888, 0);
    expect(out.emissive.getHex()).toBe(0x000000);
    expect(out.emissiveIntensity).toBe(1);
  });

  it("does not alias the original colour", () => {
    const out = fresh();
    showEmissive(out, glow, 0xff0000, 0);
    out.emissive.setHex(0x123456);
    expect(glow.emissive.getHex()).toBe(0xffffff);
  });
});

describe("emissiveFor", () => {
  const red = { color: 0xff0000, level: 0.5 };
  const blue = { color: 0x0000ff, level: 0.3 };
  const white = { color: 0xffffff, level: 1 };

  it("shows a flash over a tint over a status glow", () => {
    expect(emissiveFor(white, blue, red)).toBe(white);
    expect(emissiveFor({ ...white, level: 0 }, blue, red)).toBe(blue);
    expect(emissiveFor(null, { ...blue, level: 0 }, red)).toBe(red);
  });

  it("shows the material's own when nothing glows", () => {
    expect(emissiveFor(null, null, null)).toBeNull();
    expect(emissiveFor({ ...white, level: 0 }, null, { ...red, level: 0 })).toBeNull();
  });
});

describe("sameGlow", () => {
  it("compares colour and level, and nothing with nothing", () => {
    expect(sameGlow(null, null)).toBe(true);
    expect(sameGlow({ color: 1, level: 0.5 }, { color: 1, level: 0.5 })).toBe(true);
    expect(sameGlow({ color: 1, level: 0.5 }, { color: 1, level: 0.4 })).toBe(false);
    expect(sameGlow({ color: 1, level: 0.5 }, null)).toBe(false);
  });
});

describe("wobbleAt", () => {
  it("sways a dazed body a little, never past WOBBLE", () => {
    let most = 0;
    for (let t = 0; t < 3; t += 0.01) {
      const sway = wobbleAt(t);
      most = Math.max(most, Math.abs(sway.x), Math.abs(sway.z));
    }
    expect(most).toBeGreaterThan(WOBBLE * 0.9);
    expect(most).toBeLessThanOrEqual(WOBBLE);
  });
});

describe("afterDeath", () => {
  it("leaves a fallen player lying, then sinks and fades it", () => {
    expect(afterDeath(1, "sink")).toEqual(STANDING);
    const half = afterDeath(SINK_AFTER + SINK_SECONDS / 2, "sink");
    expect(half.sink).toBeCloseTo(SINK_DEPTH / 2);
    expect(half.opacity).toBeCloseTo(0.5);
    expect(afterDeath(10, "sink")).toEqual({ sink: SINK_DEPTH, opacity: 0, dissolve: 0 });
  });

  it("dissolves a monster's corpse before the server takes it away", () => {
    expect(afterDeath(1, "dissolve")).toEqual(STANDING);
    expect(afterDeath(DISSOLVE_AFTER + DISSOLVE_SECONDS / 2, "dissolve").dissolve).toBeCloseTo(0.5);
    expect(afterDeath(CORPSE_SECONDS - 0.5, "dissolve").dissolve).toBe(1);
  });
});
