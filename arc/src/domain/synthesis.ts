import {
  measure,
  moveInstance,
  pad,
  rotateInstance,
  type Grid,
  type ReadonlyGrid,
} from "./matrix.ts";
import type { Routine } from "./model.ts";

/**
 * Whether the routine can move the object: a move to the left or up must not
 * push it past the edge of the grid.
 */
export function movable(matrix: ReadonlyGrid, { x, y }: Routine): boolean {
  const { x: left, y: top, volume } = measure(matrix);
  return volume === 0 || (left + x >= 0 && top + y >= 0);
}

/**
 * Makes a variation of a training input: every object moved, then turned, as
 * the routine says. All copies share one canvas, the input grown right and
 * down to hold every copy, so each copy comes back as a matrix of that canvas,
 * in the order of the objects.
 */
export function vary(
  input_matrix: ReadonlyGrid,
  instance_matrices: readonly ReadonlyGrid[],
  { x, y, rotation }: Routine,
): Grid[] {
  const copies: Grid[] = instance_matrices.map((matrix) =>
    rotateInstance(moveInstance(matrix, x, y), rotation),
  );
  const matrices: ReadonlyGrid[] = [input_matrix, ...copies];
  const width: number = Math.max(
    ...matrices.map((matrix) => matrix[0]?.length ?? 0),
  );
  const height: number = Math.max(...matrices.map((matrix) => matrix.length));

  return copies.map((copy) => pad(copy, height, width, 0, 0));
}
