import { expect, it } from "vitest";
import { MovementHold } from "./movementHold";

it("blocks movement while a key from before the door is still held", () => {
  const hold = new MovementHold();
  expect(hold.allows(true)).toBe(true);
  hold.hold();
  expect(hold.allows(true)).toBe(false);
  expect(hold.allows(true)).toBe(false);
});

it("releases once every key is up", () => {
  const hold = new MovementHold();
  hold.hold();
  expect(hold.allows(true)).toBe(false);
  expect(hold.allows(false)).toBe(true);
});

it("moves again on a fresh press after the release", () => {
  const hold = new MovementHold();
  hold.hold();
  hold.allows(false);
  expect(hold.allows(true)).toBe(true);
});
