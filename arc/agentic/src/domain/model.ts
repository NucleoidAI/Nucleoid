import type { JsonValue } from "../core/json.ts";
import type { Grid } from "./matrix.ts";

/**
 * The records below are serialized into tool results and into the run log,
 * where the order of their keys is the order in which the keys were added.
 * Each record is therefore built in one place, in the order its interface
 * lists, which is the order the instruction datasets use.
 */

/** How the composed output is framed: as it is, or cropped to its objects. */
export const OUTPUT_CANVASES = ["EXACT", "FIT"] as const;

export type OutputCanvas = (typeof OUTPUT_CANVASES)[number];

/** One input and output of an ARC puzzle, as the puzzle file stores it. */
export interface ArcPair {
  input: Grid;
  output: Grid;
}

export interface Puzzle {
  train: ArcPair[];
  /** The first test pair; its output is read only to score the prediction. */
  test: ArcPair;
}

/**
 * An object as Nucleoid reports it: its `id`, and whatever properties the
 * class and its rules give it, such as `x`, `y` or `orientation`.
 */
export interface ObjectState {
  id: string;
  [property: string]: JsonValue | undefined;
}

/** What the agent generalizes from the training pairs. */
export interface WorldModel {
  class_declaration: string;
  declarations: string[];
  output_canvas: OutputCanvas;
}

/**
 * One object of a training pair: its cells in the input and in the output,
 * the statement that constructs it, the state that statement gives it and,
 * once the rules have run, its output state.
 */
export interface TrainingInstance {
  instance_name: string;
  input_instance_matrix: Grid;
  output_instance_matrix: Grid;
  implementation: string;
  input_value: ObjectState;
  output_value?: ObjectState;
}

/**
 * One object of the test input. Its output cells are the agent's drawing,
 * placed where its output state puts the object.
 */
export interface TestInstance {
  instance_name: string;
  input_instance_matrix: Grid;
  output_instance_matrix?: Grid;
  implementation: string;
  input_value: ObjectState;
  output_value?: ObjectState;
}

/**
 * How a variation changes every object of a training pair: the object is
 * moved by `x` columns and `y` rows, then turned clockwise by `rotation`
 * degrees.
 */
export interface Routine {
  x: number;
  y: number;
  rotation: number;
}

/**
 * A copy of a training object, moved and turned. The solver makes its input
 * cells; the agent constructs it, the rules give it an output state, and the
 * agent draws its output cells, as for an object of the test input.
 */
export interface SynthesizedInstance {
  instance_name: string;
  /** The training object it is a copy of. */
  source: string;
  input_instance_matrix: Grid;
  output_instance_matrix?: Grid;
  implementation?: string;
  input_value?: ObjectState;
  output_value?: ObjectState;
  misplaced?: boolean;
}
