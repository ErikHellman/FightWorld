import { describe, expect, it } from "vitest";
import { WORN_CELLS, moveSelection } from "./grid";

const bag = (row: number, col: number) => WORN_CELLS + row * 4 + col;

describe("moveSelection", () => {
  it("walks the bags", () => {
    expect(moveSelection(bag(1, 1), "Right")).toBe(bag(1, 2));
    expect(moveSelection(bag(1, 1), "Left")).toBe(bag(1, 0));
    expect(moveSelection(bag(1, 1), "Down")).toBe(bag(2, 1));
    expect(moveSelection(bag(1, 1), "Up")).toBe(bag(0, 1));
  });

  it("stops at the edges", () => {
    expect(moveSelection(bag(0, 0), "Left")).toBe(bag(0, 0));
    expect(moveSelection(bag(2, 3), "Right")).toBe(bag(2, 3));
    expect(moveSelection(bag(3, 2), "Down")).toBe(bag(3, 2));
    expect(moveSelection(1, "Up")).toBe(1);
    expect(moveSelection(2, "Right")).toBe(2);
  });

  it("crosses between the worn gear and the bags", () => {
    expect(moveSelection(1, "Down")).toBe(bag(0, 1));
    expect(moveSelection(bag(0, 2), "Up")).toBe(2);
    // The worn row is one cell shorter; the last bag column climbs to the last worn cell.
    expect(moveSelection(bag(0, 3), "Up")).toBe(2);
  });
});
