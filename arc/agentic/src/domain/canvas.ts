import { crop, type Grid } from "./matrix.ts";
import type { OutputCanvas } from "./model.ts";

const framers: Record<OutputCanvas, (matrix: Grid) => Grid> = {
  EXACT: (matrix: Grid) => matrix,
  FIT: crop,
};

/** Frames a composed output as the defined output canvas asks. */
export function frame(matrix: Grid, canvas: OutputCanvas): Grid {
  return framers[canvas](matrix);
}
