import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { AgentIdentity, AgentUsage } from "../conductor/conductor.ts";
import type { FewShotSettings } from "../data/library.ts";
import type { Grid } from "../domain/matrix.ts";
import type { ToolCall } from "../workbench/events.ts";
import type { Finding } from "../workbench/findings.ts";
import type { WorkbenchRecord } from "../workbench/progress.ts";

/**
 * What a run writes to its log: who managed the flow, the examples it had,
 * every tool call in order with its arguments and its answer, and what the
 * workbench held at the end. A run that froze a prediction adds the
 * comparison; a run that failed adds the error instead, and never the
 * expected output.
 */
export interface RunRecord extends WorkbenchRecord {
  puzzle_id: string;
  agent: AgentIdentity & {
    /**
     * The agent harness's own names for its sessions, in order. A run has
     * more than one when its agent repeated a refused call.
     */
    sessions: readonly string[];
    /** How many messages the agent received. */
    turns: number;
    /** What the harness counted; absent when it reported nothing. */
    usage: AgentUsage | undefined;
  };
  few_shot: FewShotSettings & {
    /**
     * The examples the model had in its context from the start. The ones an
     * agent asked for are among its calls instead.
     */
    examples: readonly string[];
  };
  calls: readonly ToolCall[];
  test_input_matrix: Grid;
  outcome:
    | {
        /** Whether the agent submitted although checks were open. */
        overridden: boolean;
        /** The checks that were open at submission. */
        checks: readonly Finding[];
        test_output_matrix: Grid;
        result_matrix: Grid;
        difference: number;
      }
    | { error: string };
}

/** Keeps the record of each puzzle's latest run as `<puzzle_id>.log.json`. */
export class Journal {
  constructor(private readonly directory: string) {}

  async write(record: RunRecord): Promise<void> {
    await mkdir(this.directory, { recursive: true });
    await writeFile(
      join(this.directory, `${record.puzzle_id}.log.json`),
      JSON.stringify(record, null, 2),
    );
  }
}
