import type { Dir } from "../game/gamepad";

/** Worn cells across the top row of the bags panel. */
export const WORN_CELLS = 3;
/** The bags below them, in rows of this many. */
export const BAG_COLUMNS = 4;
export const BAG_CELLS = 16;

/** Cell index to row and column: row 0 is the worn gear, rows 1 and on the bags. */
function place(index: number): { row: number; col: number } {
  if (index < WORN_CELLS) return { row: 0, col: index };
  const bag = index - WORN_CELLS;
  return { row: 1 + Math.floor(bag / BAG_COLUMNS), col: bag % BAG_COLUMNS };
}

function cellAt(row: number, col: number): number {
  if (row === 0) return Math.min(col, WORN_CELLS - 1);
  return WORN_CELLS + (row - 1) * BAG_COLUMNS + col;
}

/** The cell a D-pad press moves to; the edges hold, and moving between rows of different widths keeps the column where it can. */
export function moveSelection(index: number, dir: Dir): number {
  const rows = 1 + BAG_CELLS / BAG_COLUMNS;
  const { row, col } = place(index);
  const width = row === 0 ? WORN_CELLS : BAG_COLUMNS;
  switch (dir) {
    case "Left":
      return cellAt(row, Math.max(0, col - 1));
    case "Right":
      return cellAt(row, Math.min(width - 1, col + 1));
    case "Up":
      return row === 0 ? index : cellAt(row - 1, col);
    case "Down":
      return row === rows - 1 ? index : cellAt(row + 1, col);
  }
}
