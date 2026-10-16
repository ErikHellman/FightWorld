import { describe, expect, it } from "vitest";
import { GRAPHICS, QUALITIES, fpsText, isQuality, pickQuality, pixelRatioFor } from "./graphics";

describe("graphics", () => {
  it("spends more at each step up", () => {
    const looks = QUALITIES.map(([q]) => GRAPHICS[q]);
    for (let i = 1; i < looks.length; i++) {
      expect(looks[i]!.pixelRatio).toBeGreaterThan(looks[i - 1]!.pixelRatio);
      expect(looks[i]!.fogFar).toBeGreaterThan(looks[i - 1]!.fogFar);
    }
    for (const look of looks) {
      expect(look.fogNear).toBeLessThan(look.fogFar);
      // Past the fog nothing shows, so drawing stops a little beyond it.
      expect(look.drawDistance).toBeGreaterThanOrEqual(look.fogFar);
    }
  });

  it("guesses Low for weak devices and Medium otherwise", () => {
    expect(pickQuality(1, 8)).toBe("medium");
    expect(pickQuality(2, 8)).toBe("medium");
    expect(pickQuality(3, 4)).toBe("low");
    expect(pickQuality(1, 4)).toBe("medium");
    expect(pickQuality(1, 2)).toBe("low");
    expect(pickQuality(2, undefined)).toBe("medium");
  });

  it("caps the pixel ratio, never above the screen's own", () => {
    expect(pixelRatioFor("low", 3)).toBe(1);
    expect(pixelRatioFor("medium", 3)).toBe(1.5);
    expect(pixelRatioFor("high", 3)).toBe(2);
    expect(pixelRatioFor("high", 1)).toBe(1);
    expect(pixelRatioFor("high", 0)).toBe(1);
  });

  it("knows its qualities", () => {
    expect(isQuality("low")).toBe(true);
    expect(isQuality("ultra")).toBe(false);
    expect(isQuality(undefined)).toBe(false);
    expect(fpsText(59.6)).toBe("60 fps");
  });
});
