import { describe, expect, it } from "vitest";
import { AMBIENCE_BEDS, Ambience, type BedId, bedLevels } from "./ambience";

describe("bedLevels", () => {
  it("plays birds by day and crickets by night, crossfading through dusk", () => {
    expect(bedLevels({ night: 0, rain: 0, indoors: false })).toEqual({
      "amb.day": 1,
      "amb.night": 0,
      "amb.rain": 0,
      "amb.tavern": 0,
      "amb.fire": 0,
    });
    expect(bedLevels({ night: 1, rain: 0, indoors: false })["amb.night"]).toBe(1);
    const dusk = bedLevels({ night: 0.5, rain: 0, indoors: false });
    expect(dusk["amb.day"]).toBe(0.5);
    expect(dusk["amb.night"]).toBe(0.5);
  });

  it("lets the rain drown out the birds", () => {
    const wet = bedLevels({ night: 0, rain: 1, indoors: false });
    expect(wet["amb.rain"]).toBe(1);
    expect(wet["amb.day"]).toBeCloseTo(0.3);
  });

  it("hears the murmur and the fire in the tavern, the rain faint on its roof, and no birds", () => {
    expect(bedLevels({ night: 0, rain: 1, indoors: true })).toEqual({
      "amb.day": 0,
      "amb.night": 0,
      "amb.rain": 0.3,
      "amb.tavern": 1,
      "amb.fire": 1,
    });
  });
});

describe("the Crypt", () => {
  it("hears only its torches: no sky, no rain, no tavern", () => {
    expect(bedLevels({ night: 1, rain: 1, indoors: false, underground: true })).toEqual({
      "amb.day": 0,
      "amb.night": 0,
      "amb.rain": 0,
      "amb.tavern": 0,
      "amb.fire": 0.4,
    });
  });
});

describe("Ambience", () => {
  it("makes every bed, sets and runs each one every update, and stops them all", () => {
    const beds = new Map<BedId, { level: number; updates: number; stopped: boolean }>();
    const ambience = new Ambience((id) => {
      const bed = { level: -1, updates: 0, stopped: false };
      beds.set(id, bed);
      return {
        setLevel: (level) => {
          bed.level = level;
        },
        update: () => {
          bed.updates += 1;
        },
        stop: () => {
          bed.stopped = true;
        },
      };
    });
    expect([...beds.keys()]).toEqual([...AMBIENCE_BEDS]);
    ambience.update({ night: 1, rain: 0, indoors: false });
    expect(beds.get("amb.night")).toMatchObject({ level: 1, updates: 1 });
    expect(beds.get("amb.day")).toMatchObject({ level: 0, updates: 1 });
    ambience.stop();
    expect([...beds.values()].every((bed) => bed.stopped)).toBe(true);
  });
});
