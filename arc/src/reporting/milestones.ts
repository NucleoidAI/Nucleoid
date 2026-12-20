import type { AgentIdentity, AgentUsage } from "../conductor/conductor.ts";
import { Registry } from "../core/registry.ts";
import type { ReadonlyGrid } from "../domain/matrix.ts";
import type {
  ArcPair,
  ObjectState,
  OutputCanvas,
  Routine,
  SynthesizedInstance,
  TestInstance,
  TrainingInstance,
} from "../domain/model.ts";
import type { Finding } from "../workbench/findings.ts";

/**
 * The kinds of work an agent moves between: reading the puzzle and the
 * examples, generalizing from the training pairs, and applying the world
 * model to the test input. The agent decides when it does which.
 */
export type Stage = "study" | "learning" | "prediction";

/**
 * What a run shows as it goes. `flow.ts` calls each milestone as the event
 * it marks arrives: a tool call the workbench carried out, or something the
 * agent's harness reported. Only the entry point, for the failure, calls one
 * as well.
 *
 * Results that belong together are shown together: one milestone, one group.
 */
export interface Milestones {
  start(
    run: AgentIdentity & {
      version: string;
      puzzle_id: string;
      train: readonly ArcPair[];
      test_input_matrix: ReadonlyGrid;
    },
  ): void;

  /** The model has these examples in its context from the start. */
  examplesGiven(examples: { count: number }): void;

  /**
   * The workbench separated every input into components, before the agent's
   * first call: the training inputs in order, then the test input.
   */
  inputsSeparated(separation: {
    inputs: readonly {
      scope: "train" | "test";
      pair_number: number | undefined;
      matrix: ReadonlyGrid;
      components: readonly ReadonlyGrid[];
    }[];
  }): void;

  /** The agent turned to another kind of work. */
  stage(stage: Stage): void;

  /** The run waits for an agent that is started elsewhere. */
  agentAwaited(endpoint: { url: string; token: string }): void;
  agentTurn(turn: { turn_number: number }): void;
  agentRemark(remark: { text: string }): void;
  agentUnfinished(turn: { turn_number: number }): void;
  agentRetrying(retry: { attempt: number; error: string }): void;
  agentToolFailed(failure: { tool: string; error: string }): void;
  /**
   * The agent made the same call too often to no other end: `refused` each
   * time, or without a change to its work. Its turn ends.
   */
  agentRepeated(call: { tool: string; times: number; refused: boolean }): void;
  usage(usage: AgentUsage): void;

  puzzleRead(): void;
  examplesListed(list: { count: number }): void;
  exampleRead(example: { id: string; view: "model" | "full" }): void;
  grammarRead(): void;
  statusRead(): void;
  componentsSeparated(separation: {
    scope: "train" | "test";
    pair_number: number | undefined;
    side: "input" | "output";
    matrix: ReadonlyGrid;
    components: readonly ReadonlyGrid[];
  }): void;
  modelDefined(model: {
    revision: number;
    class_declaration: string;
    declarations: readonly string[];
    output_canvas: OutputCanvas;
  }): void;
  trainingInstancesSet(pair: {
    pair_number: number;
    input_matrix: ReadonlyGrid;
    output_matrix: ReadonlyGrid;
    instances: readonly TrainingInstance[];
    findings: readonly Finding[];
  }): void;
  testInstancesSet(test: {
    input_matrix: ReadonlyGrid;
    instances: readonly TestInstance[];
    findings: readonly Finding[];
  }): void;
  /** The rules ran over the objects of the test input, or of one or more training pairs. */
  executed(execution: {
    scope: "train" | "test";
    pairs: readonly {
      pair_number: number | undefined;
      objects: readonly ObjectState[];
    }[];
    findings: readonly Finding[];
  }): void;
  /** The solver made a variation of a training pair: its objects, moved and turned. */
  copiesSynthesized(synthesis: {
    pair_number: number;
    variation: number;
    routine: Routine;
    /** The input of the training pair the variation is made from. */
    source_matrix: ReadonlyGrid;
    /** The copies together, on the variation's canvas. */
    input_matrix: ReadonlyGrid;
    copies: number;
  }): void;
  /** The agent constructed the copies of a variation and the rules ran over them. */
  copiesExecuted(execution: {
    pair_number: number;
    variation: number;
    instances: readonly SynthesizedInstance[];
    objects: readonly ObjectState[];
  }): void;
  /** The agent drew a copy's output. No finding means the copy is validated. */
  copyRendered(rendering: {
    pair_number: number;
    variation: number;
    instance_name: string;
    input_instance_matrix: ReadonlyGrid;
    output_value: ObjectState;
    output_instance_matrix: ReadonlyGrid;
    findings: readonly Finding[];
  }): void;
  /**
   * Every copy of a variation has its drawing. The validated copies make a
   * synthesized pair; without one, nothing is kept.
   */
  pairSynthesized(synthesis: {
    pair_number: number;
    variation: number;
    validated: readonly string[];
    rejected: readonly string[];
    kept:
      { input_matrix: ReadonlyGrid; output_matrix: ReadonlyGrid } | undefined;
  }): void;
  outputRendered(rendering: {
    instance_name: string;
    input_instance_matrix: ReadonlyGrid;
    output_value: ObjectState;
    output_instance_matrix: ReadonlyGrid;
    findings: readonly Finding[];
  }): void;
  submitted(submission: {
    instances: readonly TestInstance[];
    overridden: boolean;
    findings: readonly Finding[];
  }): void;
  callRefused(refusal: {
    tool: string;
    error: string;
    /** Whether the same call met the same refusal before, with the work as it stands now. */
    repeated: boolean;
    issues: readonly Finding[];
    diagnostic: string | undefined;
  }): void;
  /** A call was carried out as before and left the work as it stood then: it changed nothing. */
  callRepeated(call: { tool: string }): void;

  comparison(canvases: {
    test_output_matrix: ReadonlyGrid;
    result_matrix: ReadonlyGrid;
  }): void;
  summary(result: {
    difference: number;
    duration: number;
    calls: number;
    /** What the agent's harness counted; `undefined` when it reported nothing. */
    usage: AgentUsage | undefined;
  }): void;

  failure(error: unknown): void;
}

export const reporters = new Registry<Milestones>("reporter");
