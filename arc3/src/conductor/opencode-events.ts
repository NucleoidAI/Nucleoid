import type { OpenCodeEvent } from "@opencode/sdk";
import type { AgentEvent } from "./conductor.ts";

/** The types of OpenCode's events that show how the agent gets on. */
export const PROGRESS_EVENTS = [
  "session.text.ended",
  "session.step.ended",
  "session.tool.input.started",
  "session.tool.failed",
  "session.retry.scheduled",
] as const satisfies readonly OpenCodeEvent["type"][];

/** What went wrong, as OpenCode words it: the kind of failure, then its message. */
export function describe(error: { type: string; message: string }): string {
  return [error.type, error.message].filter(Boolean).join(": ");
}

/** Reads the events of one OpenCode session as events of the run. */
export class EventReader {
  /** The tools the agent called, by the ID of the call: a failure names only that. */
  private readonly tools = new Map<string, string>();

  /** Returns what an event means for the run; most mean nothing. */
  read(event: OpenCodeEvent): AgentEvent | undefined {
    switch (event.type) {
      case "session.text.ended":
        return event.data.text === ""
          ? undefined
          : { type: "remark", text: event.data.text };
      case "session.step.ended": {
        const { tokens, cost } = event.data;
        return {
          type: "usage",
          usage: {
            input: tokens.input,
            output: tokens.output,
            reasoning: tokens.reasoning,
            cache_read: tokens.cache.read,
            cache_write: tokens.cache.write,
            cost,
          },
        };
      }
      case "session.tool.input.started":
        this.tools.set(event.data.id, event.data.name);
        return undefined;
      case "session.tool.failed":
        return {
          type: "tool_failed",
          tool: this.tools.get(event.data.id) ?? "",
          error: event.data.error.message,
        };
      case "session.retry.scheduled":
        return {
          type: "retrying",
          attempt: event.data.attempt,
          error: describe(event.data.error),
        };
      default:
        return undefined;
    }
  }
}
