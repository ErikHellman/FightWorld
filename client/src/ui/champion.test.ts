import { describe, expect, it } from "vitest";
import { championNotice, compass } from "./champion";

describe("compass", () => {
  it("names the direction from the village as the minimap shows it", () => {
    expect(compass(0, -100)).toBe("to the north");
    expect(compass(100, 0)).toBe("to the east");
    expect(compass(-70, 70)).toBe("to the south-west");
    expect(compass(0, 0)).toBe("in the village");
  });
});

describe("championNotice", () => {
  it("says who came and where", () => {
    expect(championNotice("Champion Black Knight", 0, 120)).toBe(
      "Champion Black Knight has come, to the south. It is marked on your map.",
    );
  });
});
