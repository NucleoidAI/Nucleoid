import type { Grid } from "../domain/matrix.ts";
import type {
  ObjectState,
  OutputCanvas,
  Routine,
  SynthesizedInstance,
  TestInstance,
  TrainingInstance,
  WorldModel,
} from "../domain/model.ts";
import type { Finding, Path } from "./findings.ts";
import type { SynthesizedPair, SynthesisOutcome } from "./progress.ts";
import type { Body } from "./tool.ts";

/** One call of a workbench tool, as the run log keeps it. */
export interface ToolCall {
  /** The call's place among the run's calls, counted from 1. */
  number: number;
  tool: string;
  arguments: unknown;
  /** The JSON document the agent received. */
  result: Body;
  /** Milliseconds from the call's start to its answer. */
  duration: number;
}

export type Failed =
  | { scope: "train"; pair: number; tries_left: number }
  | { scope: "test"; tries_left: number }
  | { scope: "synthesized"; pair: number; variation: number };

export interface Kept {
  readonly revision: number;
  readonly from: number;
  readonly model: WorldModel;
}

/** The rules' result for the objects of one training pair or of the test input. */
export type Execution =
  | {
      scope: "train";
      pair: number;
      objects: ObjectState[];
      findings: Finding[];
      failed: Failed | undefined;
    }
  | { scope: "test"; objects: ObjectState[]; findings: Finding[] };

/**
 * What an accepted call gives the run to show. The workbench displays
 * nothing itself: it hands over the data, and the flow calls the milestones.
 */
export type Display =
  | { kind: "puzzle_read" }
  | { kind: "examples_listed"; count: number }
  | { kind: "example_read"; id: string; view: "model" | "full" }
  | { kind: "grammar_read" }
  | {
      kind: "components_separated";
      scope: "train" | "test";
      pair: number | undefined;
      side: "input" | "output";
      matrix: Grid;
      components: Grid[];
    }
  | {
      kind: "model_defined";
      revision: number;
      class_declaration: string;
      declarations: string[];
      output_canvas: OutputCanvas;
    }
  | {
      kind: "training_instances_set";
      pair: number;
      input_matrix: Grid;
      output_matrix: Grid;
      instances: TrainingInstance[];
      findings: Finding[];
    }
  | {
      kind: "test_instances_set";
      input_matrix: Grid;
      instances: TestInstance[];
      findings: Finding[];
    }
  | { kind: "executed"; executions: Execution[]; kept: Kept | undefined }
  | {
      /** The solver made a variation of a training pair. */
      kind: "copies_synthesized";
      pair: number;
      variation: number;
      routine: Routine;
      /** The input of the training pair the variation is made from. */
      source_matrix: Grid;
      /** The copies together, on the variation's canvas. */
      input_matrix: Grid;
      copies: number;
    }
  | {
      /** The agent constructed the copies and the rules ran over them. */
      kind: "copies_executed";
      pair: number;
      variation: number;
      instances: SynthesizedInstance[];
      objects: ObjectState[];
      findings: Finding[];
      outcome: SynthesisOutcome;
      skipped: boolean;
    }
  | {
      /** The agent drew a copy's output. No finding means the copy is validated. */
      kind: "copy_rendered";
      pair: number;
      variation: number;
      instance_name: string;
      input_instance_matrix: Grid;
      output_value: ObjectState;
      output_instance_matrix: Grid;
      findings: Finding[];
      outcome: SynthesisOutcome;
      skipped: boolean;
    }
  | {
      kind: "output_rendered";
      instance_name: string;
      input_instance_matrix: Grid;
      output_value: ObjectState;
      output_instance_matrix: Grid;
      findings: Finding[];
    }
  | {
      kind: "submitted";
      instances: TestInstance[];
      overridden: boolean;
      findings: Finding[];
    }
  | { kind: "status_read" };

/** Why a call was refused, as the agent was told. */
export interface Refusal {
  error: string;
  issues: readonly Finding[];
  /** What Nucleoid printed, when its run is what failed. */
  diagnostic: string | undefined;
  /** The program Nucleoid was given, when its run is what failed. */
  program: string | undefined;
  failed: Failed | undefined;
  kept: Kept | undefined;
}

export type WorkbenchEvent =
  | { type: "started"; number: number; tool: string; arguments: unknown }
  | { type: "copies"; synthesized: SynthesizedPair }
  | {
      type: "instantiated";
      path: Path;
      implementation: string;
      input_instance_matrix: Grid | undefined;
      input_value: ObjectState;
    }
  | { type: "states"; path: Path; objects: ObjectState[] }
  | { type: "accepted"; call: ToolCall; display: Display }
  | { type: "refused"; call: ToolCall; refusal: Refusal }
  /** The workbench itself failed; the run cannot go on. */
  | { type: "fault"; error: unknown };

export type Observer = (event: WorkbenchEvent) => void;
