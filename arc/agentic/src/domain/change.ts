import {
  crop,
  difference,
  measure,
  rotateInstance,
  type Grid,
  type Measured,
  type ReadonlyGrid,
} from "./matrix.ts";

/** What can become of an object between the input and the output. */
export const CHANGES = [
  "unchanged",
  "moved",
  "turned",
  "mirrored",
  "recolored",
  "grown",
  "shrunk",
  "reshaped",
  "removed",
  "added",
] as const;

export type Change = (typeof CHANGES)[number];

/** How many objects each change happened to; a change that did not occur is left out. */
export type ChangeCounts = Partial<Record<Change, number>>;

/** One object's cells in the input and in the output. */
export interface Transition {
  readonly input_instance_matrix: ReadonlyGrid;
  readonly output_instance_matrix: ReadonlyGrid;
}

const QUARTER_TURNS: readonly number[] = [0, 90, 180, 270];

function equal(first: ReadonlyGrid, second: ReadonlyGrid): boolean {
  return difference(first, second) === 0;
}

function mirror(matrix: ReadonlyGrid): Grid {
  return matrix.map((row) => row.toReversed());
}

/** The cells an object covers, whatever their colors. */
export function outline(matrix: ReadonlyGrid): Grid {
  return matrix.map((row) => row.map((color) => (color === 0 ? 0 : 1)));
}

/** Whether a quarter turn, or several, makes the first figure the second. */
function turns(figure: ReadonlyGrid, into: ReadonlyGrid): boolean {
  return QUARTER_TURNS.some((degrees: number) =>
    equal(measure(rotateInstance(figure, degrees)).matrix, into),
  );
}

export function turnsOf({
  input_instance_matrix,
  output_instance_matrix,
}: Transition): number[] {
  const before: Grid = crop(input_instance_matrix);
  const after: Grid = crop(output_instance_matrix);
  return turns(mirror(before), after)
    ? []
    : QUARTER_TURNS.filter((degrees: number) =>
        equal(crop(rotateInstance(before, degrees)), after),
      );
}

/**
 * Names what became of one object, most specific first: a figure that kept its
 * cells was only moved, one that turned was not recolored, although a full
 * grid turned in place looks like both. Only an object that keeps its outline
 * can have moved as well as changed its colors; any other change of shape
 * moves the bounding box by itself.
 */
export function changesOf({
  input_instance_matrix,
  output_instance_matrix,
}: Transition): Change[] {
  const before: Measured = measure(input_instance_matrix);
  const after: Measured = measure(output_instance_matrix);

  if (before.volume === 0 || after.volume === 0) {
    if (before.volume === after.volume) return [];
    return after.volume === 0 ? ["removed"] : ["added"];
  }

  const moved: Change[] =
    before.x === after.x && before.y === after.y ? [] : ["moved"];
  if (equal(before.matrix, after.matrix)) {
    return moved.length === 0 ? ["unchanged"] : moved;
  }
  if (turns(before.matrix, after.matrix)) return ["turned"];
  if (turns(mirror(before.matrix), after.matrix)) return ["mirrored"];
  if (equal(outline(before.matrix), outline(after.matrix))) {
    return [...moved, "recolored"];
  }
  if (after.volume > before.volume) return ["grown"];
  return after.volume < before.volume ? ["shrunk"] : ["reshaped"];
}

/** Counts the changes of many objects, in the order of `CHANGES`. */
export function countChanges(transitions: readonly Transition[]): ChangeCounts {
  const found: Change[] = transitions.flatMap(changesOf);
  return Object.fromEntries(
    CHANGES.map((change): [Change, number] => [
      change,
      found.filter((other) => other === change).length,
    ]).filter(([, count]) => count > 0),
  );
}
