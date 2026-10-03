import type { Dir } from "../game/gamepad";

/** The bags panel: worn gear across the top, then the bags in rows of four. */
export const WORN_CELLS = 3;
export const BAG_COLUMNS = 4;
export const INVENTORY_ROWS = [WORN_CELLS, ...rowsOf(16, BAG_COLUMNS)];

/** Row widths for `count` cells laid out `width` to a row. */
export function rowsOf(count: number, width: number): number[] {
  const rows: number[] = [];
  for (let left = count; left > 0; left -= width) rows.push(Math.min(width, left));
  return rows;
}

/**
 * The cell a D-pad press moves to, over cells laid out in rows of the given widths.
 * The edges hold, and moving between rows of different widths keeps the column where it can.
 */
export function moveSelection(index: number, dir: Dir, rows: number[]): number {
  const startOf = (row: number) => rows.slice(0, row).reduce((a, b) => a + b, 0);
  let row = 0;
  while (row < rows.length - 1 && index >= startOf(row + 1)) row++;
  const start = startOf(row);
  const col = index - start;
  const into = (r: number) => startOf(r) + Math.min(col, rows[r]! - 1);
  switch (dir) {
    case "Left":
      return start + Math.max(0, col - 1);
    case "Right":
      return start + Math.min(rows[row]! - 1, col + 1);
    case "Up":
      return row === 0 ? index : into(row - 1);
    case "Down":
      return row === rows.length - 1 ? index : into(row + 1);
  }
}
