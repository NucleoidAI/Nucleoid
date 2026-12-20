import type { Grid } from "../domain/matrix.ts";
import type {
  ObjectState,
  OutputCanvas,
  Routine,
  SynthesizedInstance,
  TestInstance,
  TrainingInstance,
} from "../domain/model.ts";
import type { Finding } from "./findings.ts";
import type { SynthesisOutcome } from "./progress.ts";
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

/** The rules' result for the objects of one training pair or of the test input. */
export type Execution =
  | {
      scope: "train";
      pair: number;
      objects: ObjectState[];
      findings: Finding[];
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
  | { kind: "executed"; executions: Execution[] }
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
      outcome: SynthesisOutcome;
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
  /** Whether the same call met the same refusal before, with the work as it stands now. */
  repeated: boolean;
  issues: readonly Finding[];
  /** What Nucleoid printed, when its run is what failed. */
  diagnostic: string | undefined;
  /** The program Nucleoid was given, when its run is what failed. */
  program: string | undefined;
}

/** An input the workbench separated, with its components, each a matrix of the input's size. */
export interface SeparatedInput {
  scope: "train" | "test";
  /** The training pair's number, counted from 1. */
  pair: number | undefined;
  matrix: Grid;
  components: readonly Grid[];
}

export type WorkbenchEvent =
  /**
   * The workbench separated the inputs into components, as it opened on the
   * puzzle: before the agent's first call, which reads them with the puzzle.
   * The training inputs come first, in order, and the test input last.
   */
  | { type: "separated"; inputs: readonly SeparatedInput[] }
  | {
      type: "accepted";
      call: ToolCall;
      display: Display;
      /** Whether the same call left the work as it stands now before: it changed nothing. */
      repeated: boolean;
    }
  | { type: "refused"; call: ToolCall; refusal: Refusal }
  /** The workbench itself failed; the run cannot go on. */
  | { type: "fault"; error: unknown };

export type Observer = (event: WorkbenchEvent) => void;
