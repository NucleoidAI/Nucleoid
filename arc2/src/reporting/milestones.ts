import { Registry } from "../core/registry.ts";
import type { Measurement, ReadonlyGrid } from "../domain/matrix.ts";
import type { ArcPair, ObjectState, OutputCanvas } from "../domain/model.ts";

export type Phase = "learning" | "prediction";

/** The tokens one model call used, as its provider counts them. */
export interface TokenUsage {
  prompt_tokens: number;
  completion_tokens: number;
  /** The input tokens the provider read from its prompt cache, when it says. */
  cached_tokens: number | undefined;
}

/** A synthesized instance as its box shows it. */
export interface SynthesisDisplay {
  instance_name: string;
  input_instance_matrix: ReadonlyGrid;
  output_instance_matrix: ReadonlyGrid;
  output_value: ObjectState | undefined;
}

/**
 * What a run shows as it goes. `flow.ts` calls each milestone just before or
 * after the step it marks; only the model client, for its usage line and
 * prompt-cache alert, and the entry point, for the failure, call one as well.
 *
 * Results that belong together are shown together: one milestone, one group.
 */
export interface Milestones {
  start(run: {
    version: string;
    puzzle_id: string;
    train: readonly ArcPair[];
    test_input_matrix: ReadonlyGrid;
  }): void;

  learning(): void;
  inducingDeclarations(): void;
  declarationsInduced(model: {
    declarations: readonly string[];
    output_canvas: OutputCanvas;
  }): void;
  segmentingTrainingObjects(pair: {
    attempt_number: number;
    pair_number: number;
    input_matrix: ReadonlyGrid;
    output_matrix: ReadonlyGrid;
  }): void;
  trainingObjectsSegmented(segmentation: {
    instances: readonly {
      input_instance_matrix: ReadonlyGrid;
      output_instance_matrix: ReadonlyGrid;
    }[];
  }): void;
  encodingInstance(instance: { instance_name: string }): void;
  instantiatingInstance(instance: { instance_name: string }): void;
  instanceEncoded(instance: {
    instance_name: string;
    implementation: string;
    input_instance_matrix: ReadonlyGrid;
    output_instance_matrix: ReadonlyGrid;
    input_value: ObjectState;
  }): void;
  state(execution: {
    phase: Phase;
    attempt_number: number;
    objects: readonly ObjectState[];
  }): void;
  attemptFailed(failure: {
    phase: Phase;
    attempt_number: number;
    error: string;
  }): void;

  synthesizingTrainingDataset(): void;
  synthesizedInstanceValidated(
    instance: SynthesisDisplay & { pair_number: number },
  ): void;
  synthesizedInstanceRejected(
    instance: SynthesisDisplay & { output_measurement: Measurement },
  ): void;
  synthesizedInstanceFailed(instance: {
    instance_name: string;
    input_instance_matrix: ReadonlyGrid;
    output_value: ObjectState | undefined;
    error: string;
  }): void;
  synthesisFailed(failure: { pair_number: number; error: string }): void;
  synthesizedDatasetValidated(pair: {
    pair_number: number;
    input_matrix: ReadonlyGrid;
    output_matrix: ReadonlyGrid;
  }): void;
  trainingDatasetSynthesized(synthesis: { dataset: readonly unknown[] }): void;

  prediction(): void;
  segmentingTestInput(attempt: { attempt_number: number }): void;
  testInputSeparated(separation: {
    test_input_matrix: ReadonlyGrid;
    partial_matrices: readonly ReadonlyGrid[];
  }): void;
  testInputSegmented(segmentation: {
    instances: readonly { input_instance_matrix: ReadonlyGrid }[];
  }): void;
  testImplementationGenerated(instance: {
    instance_name: string;
    input_instance_matrix: ReadonlyGrid;
    implementation: string;
  }): void;
  testInstanceEncoded(instance: {
    instance_name: string;
    input_value: ObjectState;
  }): void;
  renderingOutput(instance: {
    phase: Phase;
    instance_name: string;
    input_instance_matrix: ReadonlyGrid;
    output_value: ObjectState | undefined;
  }): void;
  testOutputComposed(composition: {
    instances: readonly {
      output_instance_matrix: ReadonlyGrid;
      output_value?: ObjectState | undefined;
    }[];
  }): void;

  comparison(canvases: {
    test_output_matrix: ReadonlyGrid;
    result_matrix: ReadonlyGrid;
  }): void;
  summary(result: { difference: number; duration: number }): void;

  usage(usage: TokenUsage): void;
  promptCacheAlert(alert: { cached_tokens: number | undefined }): void;
  failure(error: unknown): void;
}

export const reporters = new Registry<Milestones>("reporter");
