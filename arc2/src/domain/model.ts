import type { JsonValue } from "../core/json.ts";
import type { Grid } from "./matrix.ts";

/**
 * The records below are serialized into prompts and into the run log, where
 * the order of their keys is the order in which the keys were added. Each
 * record is therefore built in one place, in the order its interface lists,
 * and grows only by the assignments its lifecycle names.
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
 * induced class and its rules give it, such as `x`, `y` or `orientation`.
 */
export interface ObjectState {
  id: string;
  [property: string]: JsonValue | undefined;
}

/**
 * Which way an object points, as the model answers: degrees, by the datasets'
 * convention. The answer goes into the next prompt as text, untouched.
 */
export type Orientation = number | string;

/** What the induction step infers from the training pairs. */
export interface WorldModel {
  class_declaration: string;
  declarations: string[];
  output_canvas: OutputCanvas;
}

/** One object of a training pair, as segmentation returns it. */
export interface SegmentedInstance {
  input_instance_matrix: Grid;
  output_instance_matrix: Grid;
}

/**
 * A training object once it is encoded: its name, the implementation that
 * constructs it, the state that implementation gives it and, after the rules
 * have run, its output state. A segmented instance grows into this in place.
 */
export interface Instance extends SegmentedInstance {
  instance_name: string;
  implementation: string;
  input_value: ObjectState;
  output_value?: ObjectState;
}

/** A moved and turned copy of a training object, before its output is rendered. */
export interface SynthesizedInstance {
  instance_name: string;
  input_value: ObjectState;
  output_value: ObjectState | undefined;
  implementation: string;
  input_instance_matrix: Grid;
  output_instance_matrix: Grid | undefined;
}

/** A synthesized instance with its rendered output. */
export interface RenderedInstance extends SynthesizedInstance {
  output_instance_matrix: Grid;
}

/**
 * An object of a learned pair as later prompts show it: a training object, or
 * a synthesized copy whose rendered output agrees with its output state.
 */
export interface ExampleInstance {
  instance_name: string;
  implementation: string;
  input_value: ObjectState;
  output_value?: ObjectState | undefined;
  input_instance_matrix: Grid;
  output_instance_matrix: Grid;
}

/** One object of the test input. */
export interface TestInstance {
  instance_name: string;
  implementation: string;
  input_value: ObjectState;
  input_instance_matrix: Grid;
  output_value?: ObjectState;
  output_instance_matrix?: Grid;
}

/** A test instance with its rendered output, placed on the test canvas. */
export interface RenderedTestInstance extends TestInstance {
  output_instance_matrix: Grid;
}

export interface TrainingPair {
  input_matrix: Grid;
  output_matrix: Grid;
  /** Set once the pair's objects are segmented, encoded and executed. */
  instances: ExampleInstance[] | undefined;
}

export interface LearnedPair extends TrainingPair {
  instances: ExampleInstance[];
}

/** The training pairs and, once induced, the world model they share. */
export interface TrainingSet<Pair extends TrainingPair = TrainingPair> {
  dataset: Pair[];
  class_declaration: string | undefined;
  declarations: string[] | undefined;
  output_canvas: OutputCanvas | undefined;
}

export interface InducedTrainingSet<
  Pair extends TrainingPair = TrainingPair,
> extends TrainingSet<Pair> {
  class_declaration: string;
  declarations: string[];
  output_canvas: OutputCanvas;
}

/** A training set whose every pair has its instances. */
export type LearnedTrainingSet = InducedTrainingSet<LearnedPair>;

/**
 * A segmentation that later steps rejected. Every later segmentation prompt
 * receives these, and the run log lists them. Its instances are the very
 * objects the attempt worked on, in whatever state it left them.
 */
export interface Attempt {
  dataset: {
    input_matrix: Grid | undefined;
    instances: readonly object[] | undefined;
  };
  status: "REJECTED" | undefined;
  error: string | undefined;
}

/** What a run writes to its log. */
export interface RunRecord {
  puzzle_id: string;
  train: TrainingSet;
  attempts: Attempt[];
  test_instances: TestInstance[];
  test_input_matrix: Grid;
  test_output_matrix: Grid;
  result_matrix: Grid;
  difference: number;
}

export function isLearned(pair: TrainingPair): pair is LearnedPair {
  return pair.instances !== undefined;
}

export function assertLearned(
  train: InducedTrainingSet,
): asserts train is LearnedTrainingSet {
  if (!train.dataset.every(isLearned)) {
    throw new Error("A training pair has no instances");
  }
}
