import type { Draft, Grid, Measurement, Rules, State } from "./types.ts";

export interface Issue {
  code: string;
  path: (string | number)[];
  expected?: unknown;
  actual?: unknown;
}

export interface Fault {
  error: string;
  issues: Issue[];
  diagnostic?: string;
  override?: "available";
}

export type Stage = "learning" | "synthesis" | "prediction";

export interface Scope {
  stage: Stage;
  pair_number?: number;
  test_number?: number;
}

export interface Drawn extends Draft {
  output_instance_matrix: Grid;
  output_value: State;
}

export type Display =
  | { kind: "declarations"; rules: Rules }
  | {
      kind: "training_objects";
      pair_number: number;
      attempt_number: number;
      input_matrix: Grid;
      output_matrix: Grid;
      instances: Draft[];
    }
  | {
      kind: "instance";
      phase: "train";
      instance_name: string;
      input_instance_matrix: Grid;
      output_instance_matrix: Grid;
      implementation: string;
      input_value: State;
    }
  | {
      kind: "instance";
      phase: "test";
      instance_name: string;
      input_instance_matrix: Grid;
      implementation: string;
      input_value: State;
    }
  | {
      kind: "states";
      phase: "learning" | "prediction";
      attempt_number: number;
      objects: State[];
    }
  | { kind: "synthesis" }
  | { kind: "synthesis_failed"; pair_number: number; error: string }
  | {
      kind: "copy";
      outcome: "validated" | "rejected";
      pair_number: number;
      instance_name: string;
      input_instance_matrix: Grid;
      output_instance_matrix: Grid;
      output_value: State;
      output_measurement: Measurement;
    }
  | {
      kind: "copy";
      outcome: "failed";
      rendered: boolean;
      pair_number: number;
      instance_name: string;
      input_instance_matrix: Grid;
      output_value?: State;
      error: string;
    }
  | {
      kind: "synthesized_pair";
      pair_number: number;
      input_matrix: Grid;
      output_matrix: Grid;
    }
  | {
      kind: "groups";
      attempt_number: number;
      test_input_matrix: Grid;
      partial_matrices: Grid[];
    }
  | {
      kind: "test_objects";
      group_number: number;
      partial_matrix: Grid;
      instances: Draft[];
    }
  | { kind: "drawing"; instance: Drawn }
  | { kind: "prediction"; instances: Drawn[]; output_matrix: Grid };

export type Answer =
  | ({ ok: true; open: Record<string, unknown> } & Record<string, unknown>)
  | ({ ok: false } & Fault);

export interface Snapshot {
  train: object;
  synthesized: object[];
  tests: object[];
}

export interface Call {
  tool: string;
  skill: string;
  arguments: unknown;
  outcome: "ok" | "refused" | "failed";
  fault?: Fault;
  exception?: unknown;
  scope?: Scope;
  display: Display[];
  checks?: Issue[];
  snapshot: Snapshot;
}

export interface Ending {
  error: string;
  cause?: unknown;
}

export type SolverEvent =
  | { type: "session" }
  | { type: "skill"; skill: string }
  | { type: "remark"; text: string }
  | { type: "retry"; attempt: number; error: string }
  | { type: "tool_failed"; tool: string; error: string }
  | ({ type: "call" } & Call)
  | {
      type: "ended";
      outcome?: string;
      requests: number;
      cost: number;
      error?: string;
      open: Record<string, unknown>;
    };

export type Report = (event: SolverEvent) => void;
