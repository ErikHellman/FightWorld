import { describe, expect, it } from "vitest";
import type { ZoneInfo } from "../protocol/ZoneInfo";
import { CRYPT } from "../world/cryptFixture";
import { TAVERN } from "../world/tavernFixture";
import { type AreaMap, AreaDwell, areaAt } from "./area";

// The real zones, as crates/game/src/zones.rs has them (one homestead, one tower).
const ZONES: ZoneInfo[] = [
  { kind: "Village", x: 0, z: 0, radius: 40 },
  { kind: "Farm", x: 95, z: 70, radius: 38 },
  { kind: "Temple", x: -110, z: 60, radius: 26 },
  { kind: "Graveyard", x: 115, z: -105, radius: 30 },
  { kind: "Homestead", x: -60, z: -120, radius: 14 },
  { kind: "Tower", x: -180, z: 110, radius: 8 },
];
const MAP: AreaMap = { radius: 250, zones: ZONES, tavern: TAVERN, crypt: CRYPT };

describe("areaAt", () => {
  it("names each zone's area; a homestead or a tower is meadow", () => {
    expect(areaAt(MAP, 0, 0)).toBe("village");
    expect(areaAt(MAP, 95, 70)).toBe("farm");
    expect(areaAt(MAP, -110, 60)).toBe("temple");
    expect(areaAt(MAP, 115, -105)).toBe("graveyard");
    expect(areaAt(MAP, -60, -120)).toBe("meadow");
    expect(areaAt(MAP, -180, 110)).toBe("meadow");
  });

  it("knows the tavern, far as its room lies", () => {
    expect(areaAt(MAP, TAVERN.x, TAVERN.z)).toBe("tavern");
  });

  it("plays the graveyard's song in every room of the Crypt", () => {
    expect(areaAt(MAP, CRYPT.x, CRYPT.z)).toBe("graveyard");
    expect(areaAt(MAP, CRYPT.x + 600, CRYPT.z + 200)).toBe("graveyard");
  });

  it("splits the open country by distance from the village: meadow, wilds, forest edge", () => {
    expect(areaAt(MAP, 0, 41)).toBe("meadow");
    expect(areaAt(MAP, 0, 69.9)).toBe("meadow");
    expect(areaAt(MAP, 0, 70)).toBe("wilds");
    expect(areaAt(MAP, 0, 209.9)).toBe("wilds");
    expect(areaAt(MAP, 0, 210)).toBe("forestEdge");
    expect(areaAt(MAP, -250, 0)).toBe("forestEdge");
  });
});

describe("AreaDwell", () => {
  it("takes a new area after three seconds in it", () => {
    const dwell = new AreaDwell();
    expect(dwell.update("meadow", 0)).toBe("meadow");
    expect(dwell.update("village", 1)).toBe("meadow");
    expect(dwell.update("village", 3.9)).toBe("meadow");
    expect(dwell.update("village", 4)).toBe("village");
  });

  it("does not flip along a zone's rim", () => {
    const dwell = new AreaDwell();
    dwell.update("meadow", 0);
    for (let t = 1; t < 20; t++) expect(dwell.update(t % 2 === 0 ? "village" : "meadow", t)).toBe("meadow");
  });

  it("goes into and out of the tavern at once", () => {
    const dwell = new AreaDwell();
    dwell.update("village", 0);
    expect(dwell.update("tavern", 1)).toBe("tavern");
    expect(dwell.update("village", 2)).toBe("village");
  });

  it("takes the area at once when told to", () => {
    const dwell = new AreaDwell();
    dwell.update("wilds", 0);
    expect(dwell.update("village", 1, true)).toBe("village");
  });
});
