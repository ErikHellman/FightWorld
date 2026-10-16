import { describe, expect, it } from "vitest";
import { cryptBox, cryptCenter, cryptExit, cryptRoom, keepInCrypt } from "./crypt";
import { CRYPT } from "./cryptFixture";

describe("the crypt", () => {
  it("lays its rooms out in rows, as the server does", () => {
    expect(cryptCenter(CRYPT, 0)).toEqual({ x: 2000, z: 0 });
    expect(cryptCenter(CRYPT, 5)).toEqual({ x: 2200, z: 200 });
    expect(cryptBox(CRYPT, 3)).toEqual({ x: 2600, z: 0, half_width: 10, half_depth: 14, wall: 0.5 });
  });

  it("knows which room a point is in", () => {
    expect(cryptRoom(CRYPT, 2000, 0)).toBe(0);
    expect(cryptRoom(CRYPT, 2609, 213)).toBe(7);
    expect(cryptRoom(CRYPT, 2010.5, 0)).toBeNull();
    expect(cryptRoom(CRYPT, 2000, 400)).toBeNull();
    expect(cryptRoom(CRYPT, 1800, 0)).toBeNull();
    expect(cryptRoom(CRYPT, 0, 0)).toBeNull();
    expect(cryptRoom(CRYPT, CRYPT.entrance.x, CRYPT.entrance.z)).toBeNull();
  });

  it("keeps a body off the walls of its room", () => {
    expect(keepInCrypt(CRYPT, 1, 2300, 50, 0.5)).toEqual({ x: 2209, z: 13 });
    expect(keepInCrypt(CRYPT, 4, 1900, 150, 0.5)).toEqual({ x: 1991, z: 187 });
  });

  it("finds the way out of every room, and never where the door puts people", () => {
    expect(cryptExit(CRYPT, 2000, -13)).toBe(CRYPT.exit);
    expect(cryptExit(CRYPT, 2400.3, 187)).toBe(CRYPT.exit);
    expect(cryptExit(CRYPT, 2000, -10.5)).toBeNull();
    expect(cryptExit(CRYPT, CRYPT.exit.to_x, CRYPT.exit.to_z)).toBeNull();
  });
});
