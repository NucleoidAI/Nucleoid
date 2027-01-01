export type Grid = number[][];

export interface PuzzleSummary {
  id: string;
  pairs: number;
  cover: Grid;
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

export interface PuzzleDetail {
  id: string;
  class_declaration: string;
  declarations: string[];
  output_canvas: string;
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

export type RunEvent =
  | { type: "reset"; state: RunState }
  | { type: "output"; text: string }
  | { type: "state"; state: RunState };

export interface Refused {
  error: string;
  message: string;
}
