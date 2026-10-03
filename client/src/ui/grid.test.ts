import { describe, expect, it } from "vitest";
import { INVENTORY_ROWS, WORN_CELLS, moveSelection, rowsOf } from "./grid";

const bag = (row: number, col: number) => WORN_CELLS + row * 4 + col;
const move = (index: number, dir: "Up" | "Down" | "Left" | "Right") => moveSelection(index, dir, INVENTORY_ROWS);

describe("moveSelection in the bags", () => {
  it("walks the bags", () => {
    expect(move(bag(1, 1), "Right")).toBe(bag(1, 2));
    expect(move(bag(1, 1), "Left")).toBe(bag(1, 0));
    expect(move(bag(1, 1), "Down")).toBe(bag(2, 1));
    expect(move(bag(1, 1), "Up")).toBe(bag(0, 1));
  });

  it("stops at the edges", () => {
    expect(move(bag(0, 0), "Left")).toBe(bag(0, 0));
    expect(move(bag(2, 3), "Right")).toBe(bag(2, 3));
    expect(move(bag(3, 2), "Down")).toBe(bag(3, 2));
    expect(move(1, "Up")).toBe(1);
    expect(move(2, "Right")).toBe(2);
  });

  it("crosses between the worn gear and the bags", () => {
    expect(move(1, "Down")).toBe(bag(0, 1));
    expect(move(bag(0, 2), "Up")).toBe(2);
    // The worn row is one cell shorter; the last bag column climbs to the last worn cell.
    expect(move(bag(0, 3), "Up")).toBe(2);
  });
});

describe("moveSelection in the shop", () => {
  // Two wares, one per row, then eight bag cells, then the leave button.
  const rows = [1, 1, ...rowsOf(8, 4), 1];

  it("steps down the wares into the bags and on to the leave button", () => {
    expect(moveSelection(0, "Down", rows)).toBe(1);
    expect(moveSelection(1, "Down", rows)).toBe(2);
    expect(moveSelection(2 + 4 + 3, "Down", rows)).toBe(10);
    expect(moveSelection(10, "Up", rows)).toBe(6);
  });

  it("keeps sideways moves inside a one-wide row", () => {
    expect(moveSelection(0, "Right", rows)).toBe(0);
  });
});

describe("rowsOf", () => {
  it("leaves the last row short", () => {
    expect(rowsOf(10, 4)).toEqual([4, 4, 2]);
    expect(rowsOf(0, 4)).toEqual([]);
  });
});
