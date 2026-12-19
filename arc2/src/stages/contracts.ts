import { Registry } from "../core/registry.ts";
import type { Grid, Measurement, ReadonlyGrid } from "../domain/matrix.ts";
import type {
  Attempt,
  InducedTrainingSet,
  LearnedPair,
  LearnedTrainingSet,
  ObjectState,
  Orientation,
  SegmentedInstance,
  SynthesizedInstance,
  TrainingSet,
  WorldModel,
} from "../domain/model.ts";
import type { Assistant } from "../llm/assistant.ts";
import type { World } from "../nucleoid/world.ts";
import type { Encoder } from "./encoding/encoder.ts";

/**
 * The steps of the pipeline that an algorithm can be chosen for. Each step is
 * an interface with a registry, and the configuration names the registered
 * implementation to use. A stage displays nothing: it returns the data that
 * the flow shows.
 */

/** What every stage may use. */
export interface StageServices {
  readonly assistant: Assistant;
  readonly world: World;
}

/** What a synthesizer may use as well. */
export interface SynthesisServices extends StageServices {
  readonly encoder: Encoder;
}

/** An object as far as encoding reads it; the whole record goes to the model. */
export interface Encodable {
  instance_name: string;
  input_instance_matrix: Grid;
}

/** An object as far as rendering reads it; the whole record goes to the model. */
export interface Renderable {
  instance_name: string;
  input_instance_matrix: Grid;
  input_value: ObjectState;
  output_value?: ObjectState | undefined;
}

/** An object of the test input, as segmentation returns it. */
export interface SegmentedTestInstance {
  input_instance_matrix: Grid;
}

/** Infers the object class, its rules and the output canvas from the pairs. */
export interface Inducer {
  induce(train: TrainingSet): Promise<WorldModel>;
}

/** Splits a training pair into its objects, each with its input and output. */
export interface TrainingSegmenter {
  segment(request: {
    attempts: readonly Attempt[];
    train: InducedTrainingSet;
  }): Promise<SegmentedInstance[]>;
}

/** Tells which way an object points. */
export interface Orienter {
  orient(request: {
    train: InducedTrainingSet;
    instance: Encodable;
  }): Promise<Orientation>;
}

/** Writes the Nucleoid statement that constructs an object. */
export interface Implementer {
  implement(request: {
    /** Whether the instruction datasets accompany the question. */
    few_shot: boolean;
    train: InducedTrainingSet;
    instance: Encodable;
    measurement: Measurement;
    orientation: Orientation;
  }): Promise<string>;
}

/**
 * Derives further training pairs from the learned ones. Every variation of a
 * pair yields that pair's objects, changed and encoded anew, with the output
 * state the rules give each; the flow renders and validates them.
 */
export interface Synthesizer {
  /** How many variations each training pair has. */
  readonly variations: number;
  synthesize(request: {
    train: LearnedTrainingSet;
    pair: LearnedPair;
    variation: number;
  }): Promise<SynthesizedInstance[]>;
}

/** Separates the test input into groups of cells that belong together. */
export interface Separator {
  separate(matrix: ReadonlyGrid): Grid[];
}

/** Splits the groups of the test input into its objects. */
export interface TestSegmenter {
  segment(request: {
    attempts: readonly Attempt[];
    train: LearnedTrainingSet;
    partial_matrices: readonly Grid[];
  }): Promise<SegmentedTestInstance[]>;
}

/** Draws an object as its output state describes it, placed on a canvas. */
export interface Renderer {
  render(request: {
    /** The grid whose size the placed output takes. */
    canvas: ReadonlyGrid;
    train: LearnedTrainingSet;
    instance: Renderable;
  }): Promise<Grid>;
}

export const inducers = new Registry<Inducer, StageServices>("inducer");
export const trainingSegmenters = new Registry<
  TrainingSegmenter,
  StageServices
>("training segmenter");
export const orienters = new Registry<Orienter, StageServices>("orienter");
export const implementers = new Registry<Implementer, StageServices>(
  "implementer",
);
export const synthesizers = new Registry<Synthesizer, SynthesisServices>(
  "synthesizer",
);
export const separators = new Registry<Separator, StageServices>("separator");
export const testSegmenters = new Registry<TestSegmenter, StageServices>(
  "test segmenter",
);
export const renderers = new Registry<Renderer, StageServices>("renderer");
