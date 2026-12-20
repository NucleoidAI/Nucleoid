import { isDeepStrictEqual } from "node:util";
import type { JsonValue } from "../core/json.ts";
import { frame } from "../domain/canvas.ts";
import {
  blank,
  difference,
  measure,
  merge,
  type Grid,
  type Measured,
  type Measurement,
  type ReadonlyGrid,
} from "../domain/matrix.ts";
import type {
  ObjectState,
  OutputCanvas,
  TestInstance,
  TrainingInstance,
} from "../domain/model.ts";

export type Path = readonly (string | number)[];

/**
 * Where something departs from what it should be: an error code, a field
 * path and, when they help, the value that was expected and the one found.
 * The agent reads findings, so they carry no prose.
 */
export interface Finding {
  readonly code: string;
  readonly path: Path;
  readonly expected?: JsonValue;
  readonly actual?: JsonValue;
}

/** The properties of an object state that its cells can be measured against. */
const MEASURES = ["x", "y", "width", "height", "volume"] as const;

/** How many cells one finding lists before it only counts them. */
const cellLimit = 8;

function sizeOf(matrix: ReadonlyGrid): { width: number; height: number } {
  return { width: matrix[0]?.length ?? 0, height: matrix.length };
}

/**
 * Lays instance matrices over each other on a canvas that starts as large as
 * the input, as the prediction's canvas does.
 */
function compose(
  input_matrix: ReadonlyGrid,
  matrices: readonly ReadonlyGrid[],
): Grid {
  const { width, height } = sizeOf(input_matrix);
  return merge(blank(height, width), ...matrices);
}

/** An instance matrix is as large as the grid its object lies in. */
export function sameShape(
  grid: ReadonlyGrid,
  instance_matrix: ReadonlyGrid,
  path: Path,
): Finding[] {
  const expected = sizeOf(grid);
  const actual = sizeOf(instance_matrix);
  return expected.width === actual.width && expected.height === actual.height
    ? []
    : [{ code: "shape_mismatch", path, expected, actual }];
}

/**
 * An instance must be cells of the grid it is taken from: as large as the
 * grid, not empty, and holding the grid's own color wherever it has a cell.
 */
export function unfaithful(
  grid: ReadonlyGrid,
  instance_matrix: ReadonlyGrid,
  path: Path,
): Finding[] {
  const shape: Finding[] = sameShape(grid, instance_matrix, path);
  if (shape.length > 0) {
    return shape;
  }

  const findings: Finding[] = [];
  let cells = 0;
  for (const [y, row] of instance_matrix.entries()) {
    for (const [x, value] of row.entries()) {
      if (value === 0) continue;
      cells += 1;
      if (value !== grid[y][x] && findings.length < cellLimit) {
        findings.push({
          code: "cell_mismatch",
          path: [...path, y, x],
          expected: grid[y][x],
          actual: value,
        });
      }
    }
  }
  return cells === 0 ? [{ code: "empty_instance", path }] : findings;
}

/** The cells of a grid that none of its instances holds. */
export function uncovered(
  grid: ReadonlyGrid,
  instance_matrices: readonly ReadonlyGrid[],
  path: Path,
): Finding[] {
  const covered: Grid = compose(grid, instance_matrices);
  const cells: [number, number][] = [];
  for (const [y, row] of grid.entries()) {
    for (const [x, value] of row.entries()) {
      if (value !== 0 && covered[y]?.[x] !== value) {
        cells.push([x, y]);
      }
    }
  }
  return cells.length === 0
    ? []
    : [
        {
          code: "uncovered_cells",
          path,
          expected: 0,
          actual: { count: cells.length, cells: cells.slice(0, cellLimit) },
        },
      ];
}

/**
 * The cells an instance holds together with other instances, which it names
 * by their index. Every object has cells of its own, so when an instance does
 * not fit its statement, cells of another object in its matrix say why.
 */
export function shared(
  instance_matrices: readonly ReadonlyGrid[],
  index: number,
  path: Path,
): Finding[] {
  const cells: [number, number][] = [];
  const others = new Set<number>();
  for (const [y, row] of instance_matrices[index].entries()) {
    for (const [x, value] of row.entries()) {
      if (value === 0) continue;
      const holders: number[] = [...instance_matrices.keys()].filter(
        (other: number) =>
          other !== index && instance_matrices[other][y][x] !== 0,
      );
      if (holders.length > 0) {
        cells.push([x, y]);
      }
      for (const other of holders) {
        others.add(other);
      }
    }
  }
  return cells.length === 0
    ? []
    : [
        {
          code: "shared_cells",
          path,
          expected: 0,
          actual: {
            count: cells.length,
            cells: cells.slice(0, cellLimit),
            instances: [...others].sort(
              (first: number, second: number) => first - second,
            ),
          },
        },
      ];
}

/**
 * The instances an instance holds whole, which it names by their index: each
 * of them has every one of its cells in this one. Every object has cells of
 * its own, so such an instance is more than one object, or the other one is
 * only a part of it. The matrices are as large as each other.
 */
export function contained(
  instance_matrices: readonly ReadonlyGrid[],
  index: number,
  path: Path,
): Finding[] {
  const holder: ReadonlyGrid = instance_matrices[index];
  const instances: number[] = [...instance_matrices.keys()].filter(
    (other: number) =>
      other !== index &&
      instance_matrices[other].every((row, y: number) =>
        row.every(
          (value: number, x: number) => value === 0 || holder[y][x] !== 0,
        ),
      ),
  );
  return instances.length === 0
    ? []
    : [
        {
          code: "contained_instances",
          path,
          expected: 0,
          actual: { count: instances.length, instances },
        },
      ];
}

/**
 * The measurable properties in which an object state and the cells it
 * describes disagree. A property the state does not hold as a number is not
 * compared.
 */
function disagreements(
  state: ObjectState,
  measured: Measurement,
  finding: (property: string, state: number, measured: number) => Finding,
): Finding[] {
  // An object that has no cells is described by its volume alone.
  const properties: readonly (keyof Measurement)[] =
    measured.volume === 0 ? ["volume"] : MEASURES;
  return properties.flatMap((property) => {
    const value = state[property];
    return typeof value === "number" && value !== measured[property]
      ? [finding(property, value, measured[property])]
      : [];
  });
}

/**
 * What an implementation says about its object against the object's cells in
 * the input: the input cells are the truth. A `grid` that is a list is the
 * object itself, its cells cropped to their bounding box. Only input states
 * are held to that, since the rules leave `grid` as the object came.
 */
export function misdescribed(
  state: ObjectState,
  input_instance_matrix: ReadonlyGrid,
  path: Path,
): Finding[] {
  const measured: Measured = measure(input_instance_matrix);
  const mismatch = (
    property: string,
    actual: JsonValue,
    expected: JsonValue,
  ): Finding => ({
    code: "state_mismatch",
    path: [...path, property],
    expected,
    actual,
  });
  const { grid } = state;
  return [
    ...disagreements(state, measured, mismatch),
    ...(Array.isArray(grid) && !isDeepStrictEqual(grid, measured.matrix)
      ? [mismatch("grid", grid, measured.matrix)]
      : []),
  ];
}

/**
 * The output states the rules compute for a training pair against the
 * objects' cells in the pair's output: the training output is the truth.
 */
export function replay(
  instances: readonly TrainingInstance[],
  path: Path,
): Finding[] {
  return instances.flatMap((instance, index) =>
    instance.output_value
      ? disagreements(
          instance.output_value,
          measure(instance.output_instance_matrix),
          (property, actual, expected) => ({
            code: "state_mismatch",
            path: [...path, "instances", index, "output_value", property],
            expected,
            actual,
          }),
        )
      : [],
  );
}

/**
 * The output objects of a training pair, composed as a prediction is, laid
 * over each other on the input's canvas and framed as the output canvas
 * asks, against the pair's output.
 */
export function composition(
  output_matrix: ReadonlyGrid,
  instances: readonly TrainingInstance[],
  canvas: { output_canvas: OutputCanvas; input_matrix: ReadonlyGrid },
  path: Path,
): Finding[] {
  const cells: number = difference(
    frame(
      compose(
        canvas.input_matrix,
        instances.map(({ output_instance_matrix }) => output_instance_matrix),
      ),
      canvas.output_canvas,
    ),
    output_matrix,
  );
  return cells === 0
    ? []
    : [
        {
          code: "output_mismatch",
          path: [...path, "output_matrix"],
          expected: 0,
          actual: cells,
        },
      ];
}

/**
 * The drawing of a test object or of a synthesized copy, placed, against the
 * output state the rules computed for it: the state is the truth.
 */
export function misdrawn(
  instance: Pick<TestInstance, "output_value" | "output_instance_matrix">,
  path: Path,
): Finding[] {
  const { output_value: state, output_instance_matrix: placed } = instance;
  return state && placed
    ? disagreements(state, measure(placed), (property, expected, actual) => ({
        code: "drawing_mismatch",
        path: [...path, property],
        expected,
        actual,
      }))
    : [];
}
