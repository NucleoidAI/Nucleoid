export type Grid = number[][];

export type PuzzleSet = "training" | "evaluation";

export interface PuzzleSummary {
  id: string;
  set: PuzzleSet;
  train: number;
  test: number;
  cover: Grid;
  solved: boolean;
}

export type Role = "train" | "test" | "case";

export interface PuzzleObject {
  name: string;
  input: Grid;
  output: Grid;
  implementation: string;
  input_value: unknown;
  output_value: unknown;
}

export interface PuzzlePair {
  role: Role;
  number: number;
  input: Grid;
  output: Grid;
  objects: PuzzleObject[];
}

export interface WorldModel {
  class_declaration: string;
  declarations: string[];
  output_canvas: string;
}

export interface PuzzleDetail {
  id: string;
  set: PuzzleSet;
  model: WorldModel | null;
  pairs: PuzzlePair[];
}

export interface RunState {
  status: "idle" | "running" | "finished";
  puzzle_id: string | null;
  command: string | null;
  started_at: string | null;
  ended_at: string | null;
  exit_code: number | null;
  stopped: boolean;
}

export type Scope = "train" | "test";

export type State = Record<string, unknown>;

export interface Usage {
  input: number;
  output: number;
  reasoning: number;
  cached: number;
  cost: number;
}

export interface Finding {
  code: string;
  path: (string | number)[];
  expected?: unknown;
  actual?: unknown;
}

export interface TraceObject {
  name: string;
  input: Grid | null;
  output: Grid | null;
  implementation: string | null;
  input_value: State | null;
  output_value: State | null;
}

export interface Related {
  id: string;
  closest: number | null;
  relevance: number;
  changes: Record<string, number>;
}

export interface Search {
  model: string;
  examples: number;
  related: Related[] | null;
  requests: number | null;
  input: number | null;
  cost: number | null;
  error: string | null;
}

export interface Remaining {
  operation: string;
  scope: Scope | null;
  pair: number | null;
  variation: number | null;
  pairs: number[];
  instances: string[];
  optional: boolean;
}

export interface CurrentCall {
  number: number;
  tool: string;
  scope: Scope | null;
  pair: number | null;
  variation: number | null;
  name: string | null;
}

export interface Outcome {
  difference: number;
  expected: Grid;
  result: Grid;
  overridden: boolean;
  checks: Finding[];
}

export interface Trace {
  status: "running" | "completed" | "failed";
  started_at: string;
  updated_at: string;
  conductor: string | null;
  agent: string | null;
  model: string | null;
  reasoning: boolean;
  turns: number;
  usage: Usage | null;
  calls: number;
  current: CurrentCall | null;
  remaining: Remaining[] | null;
  train: { input: Grid; output: Grid }[];
  test_input: Grid | null;
  search: Search | null;
  outcome: Outcome | null;
  error: string | null;
}

export interface Routine {
  x: number;
  y: number;
  rotation: number;
}

export interface Execution {
  scope: Scope;
  pair: number | null;
  objects: State[];
  findings: Finding[];
  tries_left: number | null;
}

export interface Synthesis {
  validated: string[];
  rejected: string[];
  undrawn: string[];
  kept: { input: Grid; output: Grid } | null;
}

export type Display =
  | { kind: "puzzle_read" }
  | { kind: "examples_listed"; count: number }
  | { kind: "example_read"; id: string; view: string }
  | { kind: "grammar_read" }
  | { kind: "status_read" }
  | {
      kind: "components_separated";
      scope: Scope;
      pair: number | null;
      side: "input" | "output";
      matrix: Grid;
      components: Grid[];
    }
  | {
      kind: "model_defined";
      revision: number;
      class_declaration: string;
      declarations: string[];
      output_canvas: string;
    }
  | {
      kind: "training_instances_set";
      pair: number;
      input: Grid;
      output: Grid;
      objects: TraceObject[];
      findings: Finding[];
    }
  | {
      kind: "test_instances_set";
      input: Grid;
      objects: TraceObject[];
      findings: Finding[];
    }
  | {
      kind: "executed";
      executions: Execution[];
      kept: { revision: number; from: number } | null;
    }
  | {
      kind: "copies_synthesized";
      pair: number;
      variation: number;
      routine: Routine;
      source: Grid;
      input: Grid;
      copies: number;
    }
  | {
      kind: "copies_executed";
      pair: number;
      variation: number;
      objects: TraceObject[];
      states: State[];
      findings: Finding[];
      synthesis: Synthesis;
      skipped: boolean;
    }
  | {
      kind: "copy_rendered";
      pair: number;
      variation: number;
      name: string;
      input: Grid;
      output: Grid;
      output_value: State;
      findings: Finding[];
      synthesis: Synthesis;
      skipped: boolean;
    }
  | {
      kind: "output_rendered";
      name: string;
      input: Grid;
      output: Grid;
      output_value: State;
      findings: Finding[];
    }
  | {
      kind: "submitted";
      objects: TraceObject[];
      overridden: boolean;
      findings: Finding[];
    }
  | { kind: "other"; name: string };

interface Mark {
  index: number;
  at: string;
}

export type Step = Mark &
  (
    | { kind: "turn"; turn: number }
    | { kind: "remark"; text: string }
    | { kind: "reasoning"; step: number; text: string }
    | { kind: "retrying"; attempt: number; error: string }
    | { kind: "tool_failed"; tool: string; error: string }
    | { kind: "unfinished"; turn: number; stuck: boolean }
    | { kind: "fault"; error: string }
    | {
        kind: "refused";
        number: number;
        tool: string;
        scope: Scope | null;
        pair: number | null;
        error: string;
        issues: Finding[];
        diagnostic: string | null;
        duration: number | null;
      }
    | {
        kind: "call";
        number: number;
        tool: string;
        duration: number | null;
        display: Display;
      }
  );

export type RunEvent =
  | { type: "reset"; state: RunState }
  | { type: "output"; text: string }
  | { type: "trace"; trace: Trace }
  | { type: "step"; step: Step }
  | { type: "state"; state: RunState };

export interface Refused {
  error: string;
  message: string;
}
