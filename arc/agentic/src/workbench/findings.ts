import { isDeepStrictEqual } from "node:util";
import type { JsonValue } from "../core/json.ts";
import { frame } from "../domain/canvas.ts";
import { outline, turnsOf } from "../domain/change.ts";
import {
  blank,
  crop,
  difference,
  measure,
  merge,
  rotateInstance,
  type Grid,
  type Measurement,
  type ReadonlyGrid,
} from "../domain/matrix.ts";
import type {
  ObjectState,
  OutputCanvas,
  SynthesizedInstance,
  TestInstance,
  TrainingInstance,
} from "../domain/model.ts";
import { drawn } from "../domain/state.ts";
import type { Label } from "../nucleoid/world.ts";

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

const SIZE = ["width", "height", "volume"] as const;

const PLACE: readonly string[] = ["id", "x", "y"];

/**
 * The farthest column or row an output state may put an object at. ARC grids
 * have at most 30 cells a side; the limit only keeps a wild state from asking
 * for a canvas that cannot be held.
 */
export const placementLimit = 1000;

const POSE: readonly string[] = [...PLACE, "orientation"];

const QUARTERS: readonly number[] = [90, 270];

/** How many cells one finding lists before it only counts them. */
const cellLimit = 8;

const relabelLimit = 8;

const word = /^[A-Za-z_][A-Za-z0-9_]*$/;

const comparedKind =
  /\bkind(?:\s+is\b(?:\s+not\b)?|\s*[!=]=)\s*(?!not\b)(["']?)([A-Za-z_][A-Za-z0-9_]*)\1(?![\w.([])/g;

type Relabel = (label?: Label) => Promise<readonly ObjectState[] | undefined>;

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

export function foreign(
  grid: ReadonlyGrid,
  instance_matrix: ReadonlyGrid,
  later: readonly ReadonlyGrid[],
  path: Path,
): Finding[] {
  const shape: Finding[] = sameShape(grid, instance_matrix, path);
  if (shape.length > 0) {
    return shape;
  }
  return instance_matrix
    .flatMap((row, y: number) =>
      row.flatMap((value: number, x: number): Finding[] =>
        value === 0 ||
        value === grid[y][x] ||
        later.some((matrix) => (matrix.at(y)?.at(x) ?? 0) !== 0)
          ? []
          : [
              {
                code: "cell_mismatch",
                path: [...path, y, x],
                expected: grid[y][x],
                actual: value,
              },
            ],
      ),
    )
    .slice(0, cellLimit);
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
 * the input: the input cells are the truth.
 */
export function misdescribed(
  state: ObjectState,
  input_instance_matrix: ReadonlyGrid,
  path: Path,
): Finding[] {
  const { color } = state;
  const colors: number[] = [...new Set(input_instance_matrix.flat())]
    .filter((cell: number) => cell !== 0)
    .sort((first: number, second: number) => first - second);
  return disagreements(
    state,
    measure(input_instance_matrix),
    (property, actual, expected) => ({
      code: "state_mismatch",
      path: [...path, property],
      expected,
      actual,
    }),
  ).concat(
    typeof color !== "number" || colors.every((cell: number) => cell === color)
      ? []
      : [
          {
            code: "state_mismatch",
            path: [...path, "color"],
            expected: colors.length === 1 ? colors[0] : colors,
            actual: color,
          },
        ],
  );
}

function misturned(instance: TrainingInstance, path: Path): Finding[] {
  const before = instance.input_value.orientation;
  const actual = instance.output_value?.orientation;
  if (typeof before !== "number" || typeof actual !== "number") {
    return [];
  }
  const direction = (degrees: number): number => ((degrees % 360) + 360) % 360;
  const expected: number[] = turnsOf(instance).map((degrees: number) =>
    direction(before + degrees),
  );
  return expected.length === 0 || expected.includes(direction(actual))
    ? []
    : [
        {
          code: "state_mismatch",
          path: [...path, "orientation"],
          expected,
          actual,
        },
      ];
}

function kept(before: ObjectState, after: ObjectState): number | undefined {
  const { orientation: from = 0 } = before;
  const { orientation: to = 0 } = after;
  if (
    typeof from !== "number" ||
    typeof to !== "number" ||
    typeof after.volume !== "number" ||
    after.volume <= 0 ||
    !SIZE.every(
      (property) =>
        typeof before[property] === "number" &&
        before[property] === after[property],
    )
  ) {
    return undefined;
  }
  const degrees: number = (((to - from) % 360) + 360) % 360;
  return degrees % 90 === 0 ? degrees : undefined;
}

function turnedMeasure(
  before: ObjectState,
  after: ObjectState,
  matrix: ReadonlyGrid,
): Measurement {
  const measured: Measurement = measure(matrix);
  const { width, height } = measured;
  return QUARTERS.includes(kept(before, after) ?? 0) &&
    after.width === height &&
    after.height === width
    ? { ...measured, width: height, height: width }
    : measured;
}

/**
 * The output states the rules compute for a training pair against the
 * objects' cells in the pair: the training pair is the truth.
 */
export function replay(
  instances: readonly TrainingInstance[],
  path: Path,
): Finding[] {
  return instances.flatMap((instance, index) =>
    instance.output_value
      ? disagreements(
          instance.output_value,
          turnedMeasure(
            instance.input_value,
            instance.output_value,
            instance.output_instance_matrix,
          ),
          (property, actual, expected) => ({
            code: "state_mismatch",
            path: [...path, "instances", index, "output_value", property],
            expected,
            actual,
          }),
        ).concat(
          misturned(instance, [...path, "instances", index, "output_value"]),
        )
      : [],
  );
}

export function comparedKinds(declarations: readonly string[]): string[] {
  return declarations.flatMap((declaration: string) =>
    Array.from(declaration.matchAll(comparedKind), ([, , kind]) => kind),
  );
}

function explained(
  instance: TrainingInstance,
  states: readonly ObjectState[],
): boolean {
  const output_value: ObjectState | undefined = states.find(
    ({ id }) => id === instance.instance_name,
  );
  return (
    output_value !== undefined &&
    replay([{ ...instance, output_value }], []).length === 0
  );
}

export async function relabelling(
  instances: readonly TrainingInstance[],
  kinds: readonly string[],
  path: Path,
  relabel: Relabel,
): Promise<Finding[]> {
  const agreed: boolean[] = instances.map(
    (instance) => replay([instance], []).length === 0,
  );
  const disagreeing = instances
    .flatMap((instance, index: number) => {
      const { kind } = instance.input_value;
      return !agreed[index] &&
        typeof kind === "string" &&
        word.test(instance.instance_name)
        ? [{ instance, index, kind }]
        : [];
    })
    .slice(0, relabelLimit);
  if (disagreeing.length === 0) {
    return [];
  }

  const unlabelled = await relabel();
  if (
    unlabelled?.length !== instances.length ||
    !instances.every(({ instance_name, output_value }) =>
      isDeepStrictEqual(
        unlabelled.find(({ id }) => id === instance_name),
        output_value,
      ),
    )
  ) {
    return [];
  }

  const candidates: string[] = [
    ...new Set([...kinds, "unknown", "default"]),
  ].filter((kind: string) => word.test(kind));
  const mislabelled: Finding[] = [];
  const unexplained: Finding[] = [];
  for (const { instance, index, kind: own } of disagreeing) {
    const tried: string[] = [];
    const explaining: string[] = [];
    for (const kind of candidates
      .filter((candidate: string) => candidate !== own)
      .slice(0, relabelLimit)) {
      const states = await relabel({
        instance_name: instance.instance_name,
        kind,
      });
      if (!states) {
        continue;
      }
      tried.push(kind);
      if (
        instances.every(
          (other, at: number) =>
            (at !== index && !agreed[at]) || explained(other, states),
        )
      ) {
        explaining.push(kind);
      }
    }
    if (explaining.length > 0) {
      mislabelled.push({
        code: "kind_mismatch",
        path: [...path, "instances", index, "input_value", "kind"],
        expected: explaining,
        actual: own,
      });
    } else if (tried.length > 0) {
      unexplained.push({
        code: "rule_mismatch",
        path: [...path, "instances", index, "output_value"],
        actual: { kinds: [own, ...tried] },
      });
    }
  }
  return mislabelled.length > 0 ? mislabelled : unexplained;
}

export function unseen(
  instances: readonly TestInstance[],
  kinds: readonly string[],
  path: Path,
): Finding[] {
  const expected: string[] = [...new Set([...kinds, "unknown"])];
  return instances.flatMap(
    ({ input_value: { kind } }, index: number): Finding[] =>
      typeof kind === "string" && !expected.includes(kind)
        ? [
            {
              code: "unseen_kind",
              path: [...path, "instances", index, "input_value", "kind"],
              expected,
              actual: kind,
            },
          ]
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

function alike(
  first: ObjectState,
  second: ObjectState,
  apart: readonly string[],
): boolean {
  const rest = (state: ObjectState): Record<string, JsonValue | undefined> =>
    Object.fromEntries(
      Object.entries(state).filter(([property]) => !apart.includes(property)),
    );
  return isDeepStrictEqual(rest(first), rest(second));
}

function turned(matrix: ReadonlyGrid, degrees: number): Grid {
  return crop(rotateInstance(matrix, degrees));
}

function holds(
  rule: "turn" | "cells",
  witnesses: readonly TrainingInstance[],
): boolean {
  const seen = (matrix: ReadonlyGrid): ReadonlyGrid =>
    rule === "turn" ? outline(matrix) : matrix;
  const shown: boolean[] = witnesses.flatMap((witness) => {
    const { input_value: before, output_value: after } = witness;
    const degrees: number | undefined = after && kept(before, after);
    return !after ||
      degrees === undefined ||
      (rule === "cells" && !alike(before, after, POSE))
      ? []
      : [
          isDeepStrictEqual(
            seen(crop(witness.output_instance_matrix)),
            seen(turned(witness.input_instance_matrix, degrees)),
          ),
        ];
  });
  return shown.length > 0 && shown.every(Boolean);
}

export function unplaced(
  states: readonly ObjectState[],
  path: Path,
): Finding[] {
  return states.filter(drawn).flatMap((state: ObjectState) =>
    ["x", "y"].flatMap((property: string): Finding[] => {
      const { [property]: offset } = state;
      const at: Path = [...path, state.id, property];
      if (typeof offset !== "number" || !Number.isInteger(offset)) {
        return [
          {
            code: "not_integer",
            path: at,
            ...(offset === undefined ? {} : { actual: offset }),
          },
        ];
      }
      return offset >= 0 && offset <= placementLimit
        ? []
        : [
            {
              code: "out_of_range",
              path: at,
              expected: { minimum: 0, maximum: placementLimit },
              actual: offset,
            },
          ];
    }),
  );
}

/**
 * The drawing of a test object or of a synthesized copy, placed, against the
 * output state the rules computed for it: the state is the truth. Its figure
 * is that of the training objects with such states, or the input figure that
 * the state keeps.
 */
export function misdrawn(
  instance: Pick<
    SynthesizedInstance,
    | "input_instance_matrix"
    | "input_value"
    | "output_value"
    | "output_instance_matrix"
  >,
  witnesses: readonly TrainingInstance[],
  path: Path,
): Finding[] {
  const {
    input_instance_matrix,
    input_value: before,
    output_value: state,
    output_instance_matrix: placed,
  } = instance;
  if (!before || !state || !placed) {
    return [];
  }
  const degrees: number | undefined = kept(before, state);
  const turn: number | undefined =
    degrees !== undefined && holds("turn", witnesses) ? degrees : undefined;
  const sized = (read: ObjectState): Finding[] =>
    disagreements(read, measure(placed), (property, expected, actual) => ({
      code: "drawing_mismatch",
      path: [...path, property],
      expected,
      actual,
    }));
  if (!drawn(state)) {
    return sized(state);
  }

  const figure: Grid = crop(input_instance_matrix);
  const twins: Grid[] = witnesses
    .filter(
      ({ input_instance_matrix: cells, input_value, output_value }) =>
        output_value !== undefined &&
        isDeepStrictEqual(crop(cells), figure) &&
        alike(input_value, before, PLACE) &&
        alike(output_value, state, PLACE),
    )
    .map(({ output_instance_matrix }) => crop(output_instance_matrix));
  let read: ObjectState = QUARTERS.includes(turn ?? 0)
    ? { ...state, width: state.height, height: state.width }
    : state;
  let property = "crop";
  let expected: Grid | undefined;
  let actual: Grid = crop(placed);
  if (
    twins.length > 0 &&
    twins.every((twin: Grid) => isDeepStrictEqual(twin, twins[0]))
  ) {
    [expected] = twins;
    read = { ...state, ...sizeOf(expected) };
  } else if (turn !== undefined) {
    expected = turned(figure, turn);
    if (!alike(before, state, POSE) || !holds("cells", witnesses)) {
      property = "outline";
      expected = outline(expected);
      actual = outline(actual);
    }
  }
  const findings: Finding[] = sized(read);
  return expected === undefined || isDeepStrictEqual(actual, expected)
    ? findings
    : [
        ...findings,
        {
          code: "drawing_mismatch",
          path: [...path, property],
          expected,
          actual,
        },
      ];
}
