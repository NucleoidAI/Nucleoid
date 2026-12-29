export type Grid = number[][];

/** Whether a value is a rectangular grid of the ARC colors `0` through `9`. */
export function isGrid(value: unknown): value is Grid {
  return (
    Array.isArray(value) &&
    value.length > 0 &&
    value.every(
      (row: unknown) =>
        Array.isArray(row) &&
        row.length > 0 &&
        row.length === value[0].length &&
        row.every(
          (cell: unknown) =>
            Number.isInteger(cell) && Number(cell) >= 0 && Number(cell) <= 9,
        ),
    )
  );
}

/** The grid cropped to its nonzero cells, or `[]` when every cell is `0`. */
export function crop(grid: Grid): Grid {
  const rows: number[] = grid.flatMap((row, y) =>
    row.some((cell) => cell !== 0) ? [y] : [],
  );
  const cols: number[] = (grid[0] ?? []).flatMap((_, x) =>
    grid.some((row) => row[x] !== 0) ? [x] : [],
  );
  if (rows.length === 0) return [];
  return grid
    .slice(rows[0], rows[rows.length - 1] + 1)
    .map((row) => row.slice(cols[0], cols[cols.length - 1] + 1));
}

/** Counts the cells in which two grids differ, their shapes included. */
export function difference(first: Grid, second: Grid): number {
  let cells = 0;
  for (let y = 0; y < Math.max(first.length, second.length); y++) {
    const a: number[] = first[y] ?? [];
    const b: number[] = second[y] ?? [];
    for (let x = 0; x < Math.max(a.length, b.length); x++) {
      if (a[x] !== b[x]) cells++;
    }
  }
  return cells;
}

/**
 * The answer in a model's reply: its last `[[...], [...]]`, since a model that
 * explains itself repeats the input first and concludes with the output.
 */
export function findGrid(reply: string): Grid {
  const last: string | undefined = reply
    .match(/\[\s*\[[\d\s,]*\](?:\s*,\s*\[[\d\s,]*\])*\s*,?\s*\]/g)
    ?.at(-1);
  if (last === undefined) throw new Error("The reply contains no grid");
  const grid: unknown = JSON.parse(last.replace(/,(\s*\])/g, "$1"));
  if (!isGrid(grid)) {
    throw new Error("The reply's grid is not a rectangle of colors 0 to 9");
  }
  return grid;
}
