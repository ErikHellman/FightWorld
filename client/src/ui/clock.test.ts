import { describe, expect, it } from "vitest";
import type { DayLengths } from "../protocol/DayLengths";
import { clockText } from "./clock";

const DAY: DayLengths = { dawn: 180, day: 720, dusk: 180, night: 360 };

describe("clockText", () => {
  it("counts 24 hours from dawn at five", () => {
    expect(clockText(0, DAY, false)).toBe("☀ 05:00");
    expect(clockText(180, DAY, false)).toBe("☀ 08:00");
    expect(clockText(180 + 360 + 30, DAY, false)).toBe("☀ 14:30");
    expect(clockText(1439.99, DAY, false)).toBe("☾ 04:59");
  });

  it("shows the moon at night and the rain when it rains", () => {
    expect(clockText(180 + 720 + 180, DAY, false)).toBe("☾ 23:00");
    expect(clockText(180 + 720 + 179, DAY, false)).toBe("☀ 22:59");
    expect(clockText(500, DAY, true)).toMatch(/^☂ /);
    expect(clockText(1200, DAY, true)).toMatch(/^☂ /);
  });
});
