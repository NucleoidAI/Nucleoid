import type { AgentIdentity, AgentUsage } from "../conductor/conductor.ts";
import { Registry } from "../core/registry.ts";
import type { SearchResult, SearchSettings } from "../data/search.ts";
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
export type Stage = "search" | "study" | "learning" | "prediction";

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

  /** The agent turned to another kind of work. */
  stage(stage: Stage): void;

  examplesSearched(search: SearchSettings & { count: number }): void;
  relatedFound(result: SearchResult): void;
  searchFailed(failure: { error: string }): void;

  /** The run waits for an agent that is started elsewhere. */
  agentAwaited(endpoint: { url: string; token: string }): void;
  agentTurn(turn: { turn_number: number }): void;
  agentReasoning(reasoning: { step: number; text: string }): void;
  agentRemark(remark: { text: string }): void;
  agentUnfinished(turn: { turn_number: number; stuck: boolean }): void;
  agentRetrying(retry: { attempt: number; error: string }): void;
  agentToolFailed(failure: { tool: string; error: string }): void;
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
  instancesFailed(failure: {
    pair_number: number | undefined;
    tries_left: number;
  }): void;
  modelKept(model: { revision: number; from: number }): void;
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
    findings: readonly Finding[];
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
    skipped: boolean;
  }): void;
  synthesisSkipped(synthesis: { pair_number: number; variation: number }): void;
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
    issues: readonly Finding[];
    diagnostic: string | undefined;
  }): void;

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
