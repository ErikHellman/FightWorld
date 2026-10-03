import { describe, expect, it } from "vitest";
import { forward } from "../game/orbit";
import { arrivalYaw, inRoom, keepInside, passage } from "./tavern";
import { TAVERN } from "./tavernFixture";

describe("tavern", () => {
  it("knows the room", () => {
    expect(inRoom(TAVERN, 0, 1000)).toBe(true);
    expect(inRoom(TAVERN, 0, 0)).toBe(false);
    expect(inRoom(TAVERN, 10.5, 1000)).toBe(false);
  });

  it("keeps a body off the walls as the server does", () => {
    expect(keepInside(TAVERN, -50, 1000, 0.5)).toEqual({ x: -9, z: 1000 });
    expect(keepInside(TAVERN, 3, 1050, 0.5)).toEqual({ x: 3, z: 1007 });
  });

  it("finds the doorway someone stands in, and never at an arrival", () => {
    expect(passage(TAVERN, TAVERN.entrance.x, -21.3)).toBe(TAVERN.entrance);
    expect(passage(TAVERN, 0.5, 993.2)).toBe(TAVERN.exit);
    expect(passage(TAVERN, 0, 1000)).toBeNull();
    expect(passage(TAVERN, TAVERN.entrance.to_x, TAVERN.entrance.to_z)).toBeNull();
    expect(passage(TAVERN, TAVERN.exit.to_x, TAVERN.exit.to_z)).toBeNull();
  });

  it("turns the camera to look the way a door leads", () => {
    const ahead = forward(arrivalYaw(TAVERN.entrance));
    expect(ahead.x).toBeCloseTo(0);
    expect(ahead.z).toBeCloseTo(1);
  });
});
