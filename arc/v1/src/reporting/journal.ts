import { exceptionOf, RunLog } from "../../../ref/src/lib/run-log.ts";
import type { AgentIdentity, AgentUsage } from "../conductor/conductor.ts";
import type { Grid } from "../domain/matrix.ts";
import type { ToolCall, WorkbenchEvent } from "../workbench/events.ts";
import type { Finding } from "../workbench/findings.ts";
import type { WorkbenchRecord } from "../workbench/progress.ts";
import type { Workbench } from "../workbench/workbench.ts";

/**
 * What a run writes to its log: who managed the flow, every tool call in
 * order with its arguments and its answer, and what the workbench held at the
 * end. A run that froze a prediction adds the comparison; a run that failed
 * adds the error instead, and never the expected output.
 */
export interface RunRecord extends WorkbenchRecord {
  puzzle_id: string;
  agent: AgentIdentity & {
    /** The agent harness's own name for the conversation, if it told one. */
    session: string | undefined;
    /** How many messages the agent received. */
    turns: number;
    /** What the harness counted; absent when it reported nothing. */
    usage: AgentUsage | undefined;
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
export class Journal extends RunLog {
  constructor(directory: string, puzzle_id: string) {
    super("v1", puzzle_id, directory);
  }

  observe(workbench: Workbench, event: WorkbenchEvent): void {
    switch (event.type) {
      case "started":
        this.checkpoint(event.tool, { current_call: event });
        break;
      case "copies":
      case "instantiated":
      case "states":
        this.event(event.type, {
          ...event,
          number: workbench.calls.length + 1,
        });
        break;
      case "fault":
        this.event("fault", { exception: exceptionOf(event.error) });
        break;
      case "accepted":
      case "refused":
        this.event(
          event.type,
          {
            number: event.call.number,
            tool: event.call.tool,
            ...(event.type === "accepted" ? { display: event.display } : {}),
          },
          {
            ...workbench.record(),
            calls: workbench.calls,
            current_call: undefined,
          },
        );
        break;
    }
  }
}
