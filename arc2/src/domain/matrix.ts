/** A grid of ARC colors, `0` through `9`, as rows of cells; `0` is the background. */
export type Grid = number[][];

export type ReadonlyGrid = readonly (readonly number[])[];

/** A grid whose colors are replaced by letters ranked by frequency; `0` stays `0`. */
export type Silhouette = (number | string)[][];

/** The bounding box of a grid's nonzero cells and their count. */
export interface Measurement {
  x: number;
  y: number;
  width: number;
  height: number;
  volume: number;
}

export interface Measured extends Measurement {
  /** The grid cropped to its bounding box, or `[]` when every cell is `0`. */
  matrix: Grid;
}

/** How `separate` groups the nonzero cells of a grid. */
export interface Separation {
  /** `4` joins cells that share a side; `8` also joins cells that share a corner. */
  connectivity: 4 | 8;
  /** Whether joined cells must have the same color. */
  same_color: boolean;
  /** How many cells may lie between two cells that still join. */
  gap: number;
}

export function blank(rows: number, cols: number): Grid {
  return Array.from({ length: rows }, () => Array<number>(cols).fill(0));
}

export function crop(matrix: ReadonlyGrid): Grid {
  return measure(matrix).matrix;
}

export function measure(matrix: ReadonlyGrid): Measured {
  const rows: number = matrix.length;
  const cols: number = matrix[0]?.length ?? 0;
  let top: number = rows;
  let bottom = -1;
  let left: number = cols;
  let right = -1;
  let volume = 0;

  for (let y = 0; y < rows; y++) {
    const row = matrix[y];
    if (row.length !== cols) {
      throw new Error("Matrix must be rectangular for cropping");
    }
    for (let x = 0; x < cols; x++) {
      if (row[x] === 0) continue;
      volume++;
      top = Math.min(top, y);
      bottom = y;
      left = Math.min(left, x);
      right = Math.max(right, x);
    }
  }

  if (bottom === -1) {
    return { matrix: [], x: 0, y: 0, width: 0, height: 0, volume: 0 };
  }
  return {
    matrix: matrix
      .slice(top, bottom + 1)
      .map((row) => row.slice(left, right + 1)),
    x: left,
    y: top,
    width: right - left + 1,
    height: bottom - top + 1,
    volume,
  };
}

const LETTERS = "ABCDEFGHI";

/**
 * Writes each color as a letter ranked by how often it occurs in the matrix:
 * the most frequent color is A, the next B, and so on, while 0 stays 0. A tie
 * goes to the color read first, as Map keys keep insertion order and sort is
 * stable.
 */
export function silhouette(matrix: ReadonlyGrid): Silhouette {
  const counts = new Map<number, number>();
  for (const row of matrix) {
    for (const value of row) {
      if (!Number.isInteger(value) || value < 0 || value > 9) {
        throw new Error(
          `Matrix cell ${JSON.stringify(value)} is not a color from 0 to 9`,
        );
      }
      if (value === 0) continue;
      counts.set(value, (counts.get(value) ?? 0) + 1);
    }
  }

  const ranked: number[] = [...counts.keys()].sort(
    (a: number, b: number) => (counts.get(b) ?? 0) - (counts.get(a) ?? 0),
  );

  return matrix.map((row) =>
    row.map((value: number) =>
      value === 0 ? 0 : LETTERS[ranked.indexOf(value)],
    ),
  );
}

/**
 * Places the matrix on a zero canvas of at least rows by cols, its top-left
 * cell at the given offsets. The canvas grows right or down when the matrix
 * reaches past it.
 */
export function pad(
  matrix: ReadonlyGrid,
  rows: number,
  cols: number,
  left: number,
  top: number,
): Grid {
  if (rows < 0 || cols < 0) {
    throw new Error("Padding dimensions must be non-negative");
  }
  if (left < 0 || top < 0) {
    throw new Error("Padding offsets must be non-negative");
  }
  const sourceRows: number = matrix.length;
  const sourceCols: number = matrix[0]?.length ?? 0;
  const result: Grid = blank(
    Math.max(rows, top + sourceRows),
    Math.max(cols, left + sourceCols),
  );

  for (let y = 0; y < sourceRows; y++) {
    const row = matrix[y];
    if (row.length !== sourceCols) {
      throw new Error("Matrix must be rectangular for padding");
    }
    for (let x = 0; x < sourceCols; x++) {
      result[y + top][x + left] = row[x];
    }
  }

  return result;
}

/**
 * Turns the instance inside the matrix, all of its nonzero cells, clockwise by
 * a multiple of 90 degrees, the direction in which orientation counts, so the
 * turn from one orientation to another is their difference. The matrix is
 * cropped to the instance, which turns in place: its bounding box keeps the
 * top-left corner that measure reports, and a quarter turn swaps its width and
 * height. The canvas keeps the matrix's size and grows right or down, as pad
 * does, when the turned instance needs more room.
 */
export function rotateInstance(matrix: ReadonlyGrid, degrees: number): Grid {
  if (!Number.isInteger(degrees) || degrees % 90 !== 0) {
    throw new Error(
      `Rotation ${JSON.stringify(degrees)} is not a multiple of 90 degrees`,
    );
  }
  const rows: number = matrix.length;
  const cols: number = matrix[0]?.length ?? 0;
  for (const row of matrix) {
    if (row.length !== cols) {
      throw new Error("Matrix must be rectangular for rotating");
    }
  }

  const { matrix: instance, x, y, width, height } = measure(matrix);
  const turns: number = (((degrees / 90) % 4) + 4) % 4;
  const quarter: boolean = turns % 2 === 1;
  const rotated: Grid = Array.from(
    { length: quarter ? width : height },
    (_, row: number) =>
      Array.from({ length: quarter ? height : width }, (_, column: number) => {
        switch (turns) {
          case 1:
            return instance[height - 1 - column][row];
          case 2:
            return instance[height - 1 - row][width - 1 - column];
          case 3:
            return instance[column][width - 1 - row];
          default:
            return instance[row][column];
        }
      }),
  );
  return pad(rotated, rows, cols, x, y);
}

/**
 * Pushes the instance inside the matrix, all of its nonzero cells, by x columns
 * and y rows. The matrix is cropped to the instance, whose bounding box leaves
 * the position measure reports by that offset; negative offsets push left or
 * up. The canvas keeps the matrix's size and grows right or down, as pad does,
 * when the pushed instance needs more room.
 */
export function moveInstance(matrix: ReadonlyGrid, x: number, y: number): Grid {
  const offset: string = JSON.stringify({ x, y });
  if (!Number.isInteger(x) || !Number.isInteger(y)) {
    throw new Error(`Move offset ${offset} must be integers`);
  }
  const rows: number = matrix.length;
  const cols: number = matrix[0]?.length ?? 0;
  const { matrix: instance, x: left, y: top, volume } = measure(matrix);
  if (volume === 0) {
    return pad(instance, rows, cols, 0, 0);
  }
  if (left + x < 0 || top + y < 0) {
    throw new Error(
      `Move offset ${offset} pushes the instance past the left or top edge`,
    );
  }
  return pad(instance, rows, cols, left + x, top + y);
}

/**
 * Lays the matrices over each other on a canvas as large as the largest of
 * them. A nonzero cell covers what earlier matrices put there.
 */
export function merge(...matrices: ReadonlyGrid[]): Grid {
  if (matrices.length === 0) {
    throw new Error("At least one matrix is required for merging");
  }
  const rows: number = Math.max(...matrices.map((matrix) => matrix.length));
  const cols: number = Math.max(
    ...matrices.map((matrix) => matrix[0]?.length ?? 0),
  );

  const result: Grid = blank(rows, cols);

  for (const matrix of matrices) {
    const padded: Grid = pad(matrix, rows, cols, 0, 0);
    for (let y = 0; y < rows; y++) {
      for (let x = 0; x < cols; x++) {
        if (padded[y][x] !== 0) {
          result[y][x] = padded[y][x];
        }
      }
    }
  }

  return result;
}

/**
 * Lists the steps from a cell to every cell at most reach steps away, moving
 * along sides only with connectivity 4 and across corners as well with 8.
 */
function neighborhood(connectivity: 4 | 8, reach: number): [number, number][] {
  const steps: [number, number][] = [];
  for (let y = -reach; y <= reach; y++) {
    for (let x = -reach; x <= reach; x++) {
      const distance: number =
        connectivity === 8
          ? Math.max(Math.abs(x), Math.abs(y))
          : Math.abs(x) + Math.abs(y);
      if (distance > 0 && distance <= reach) steps.push([x, y]);
    }
  }
  return steps;
}

/**
 * Separates the nonzero cells of the matrix into groups of adjacent cells, one
 * matrix per group. Connectivity 4 joins cells that share a side, and 8 also
 * joins cells that share only a corner. Any two adjacent nonzero cells join,
 * whatever their colors, unless same_color asks them to have the same color.
 * A gap lets cells join across up to that many cells between them, whatever
 * those cells hold: two cells join when one is at most gap + 1 steps from the
 * other, so a gap of 0 joins only adjacent cells. Each group keeps the
 * matrix's size, with its cells where they are and 0 everywhere else, as
 * instance matrices do, so merge puts the groups back together. Groups come in
 * reading order of their first cell.
 */
export function separate(
  matrix: ReadonlyGrid,
  { connectivity, same_color, gap }: Separation,
): Grid[] {
  // The settings come from a configuration file, so their values are checked
  // here as well as by their types.
  if ((connectivity as number) !== 4 && (connectivity as number) !== 8) {
    throw new Error(
      `Connectivity ${JSON.stringify(connectivity)} is not 4 or 8`,
    );
  }
  if (!Number.isInteger(gap) || gap < 0) {
    throw new Error(
      `Gap ${JSON.stringify(gap)} must be an integer of 0 or more`,
    );
  }
  const rows: number = matrix.length;
  const cols: number = matrix[0]?.length ?? 0;
  for (const row of matrix) {
    if (row.length !== cols) {
      throw new Error("Matrix must be rectangular for separating");
    }
  }

  const neighbors: [number, number][] = neighborhood(connectivity, gap + 1);
  const grouped: boolean[][] = Array.from({ length: rows }, () =>
    Array<boolean>(cols).fill(false),
  );
  const groups: Grid[] = [];

  for (let y = 0; y < rows; y++) {
    for (let x = 0; x < cols; x++) {
      if (matrix[y][x] === 0 || grouped[y][x]) continue;

      const group: Grid = blank(rows, cols);
      const pending: [number, number][] = [[x, y]];
      grouped[y][x] = true;

      for (let cell = pending.pop(); cell; cell = pending.pop()) {
        const [cellX, cellY] = cell;
        group[cellY][cellX] = matrix[cellY][cellX];

        for (const [stepX, stepY] of neighbors) {
          const nextX: number = cellX + stepX;
          const nextY: number = cellY + stepY;
          if (nextX < 0 || nextY < 0 || nextX >= cols || nextY >= rows) {
            continue;
          }
          const value: number = matrix[nextY][nextX];
          if (value === 0 || grouped[nextY][nextX]) continue;
          if (same_color && value !== matrix[cellY][cellX]) continue;
          grouped[nextY][nextX] = true;
          pending.push([nextX, nextY]);
        }
      }

      groups.push(group);
    }
  }

  return groups;
}

/** Counts the cells in which two matrices differ, their shapes included. */
export function difference(first: ReadonlyGrid, second: ReadonlyGrid): number {
  let mismatches = 0;
  const rows: number = Math.max(first.length, second.length);

  for (let y = 0; y < rows; y++) {
    const firstRow: readonly number[] | undefined = first[y];
    const secondRow: readonly number[] | undefined = second[y];

    if (!firstRow || !secondRow) {
      // An extra empty row is still a shape mismatch.
      mismatches += Math.max(firstRow?.length ?? 0, secondRow?.length ?? 0, 1);
      continue;
    }

    const cols: number = Math.max(firstRow.length, secondRow.length);

    for (let x = 0; x < cols; x++) {
      if (firstRow[x] !== secondRow[x]) {
        mismatches++;
      }
    }
  }

  return mismatches;
}
