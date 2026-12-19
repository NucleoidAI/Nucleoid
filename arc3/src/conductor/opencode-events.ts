import * as z from "zod";
import type { AgentUsage } from "./conductor.ts";

/**
 * The events `opencode run --format json` prints, one JSON document a line,
 * as far as a run reads them. Anything else in an event passes unread, and an
 * event of a type the run does not know is skipped.
 */
const EventSchema = z.looseObject({
  type: z.string(),
  sessionID: z.string().optional(),
  attempt: z.number().optional(),
  part: z
    .looseObject({
      text: z.string().optional(),
      tool: z.string().optional(),
      cost: z.number().optional(),
      tokens: z
        .looseObject({
          input: z.number().optional(),
          output: z.number().optional(),
          reasoning: z.number().optional(),
          cache: z
            .looseObject({
              read: z.number().optional(),
              write: z.number().optional(),
            })
            .optional(),
        })
        .optional(),
      state: z
        .looseObject({
          status: z.string().optional(),
          error: z.unknown().optional(),
        })
        .optional(),
    })
    .optional(),
  error: z
    .looseObject({
      type: z.string().optional(),
      message: z.string().optional(),
    })
    .optional(),
});

/** What one printed event means for the run. */
export type Signal =
  | { kind: "remark"; text: string }
  | { kind: "usage"; usage: AgentUsage }
  | { kind: "tool_failed"; tool: string; error: string }
  | { kind: "retrying"; attempt: number; error: string }
  | { kind: "error"; message: string };

export interface Reading {
  /** OpenCode's ID of the conversation, which a later turn continues. */
  session: string | undefined;
  signal: Signal | undefined;
}

function text(value: unknown): string {
  return typeof value === "string" ? value : JSON.stringify(value);
}

/** Reads one line of OpenCode's output; a line that is not an event reads as nothing. */
export function read(line: string): Reading | undefined {
  let document: unknown;
  try {
    document = JSON.parse(line);
  } catch {
    return undefined;
  }
  const parsed = EventSchema.safeParse(document);
  if (!parsed.success) {
    return undefined;
  }
  const { type, sessionID: session, attempt, part, error } = parsed.data;
  const message: string =
    [error?.type, error?.message].filter(Boolean).join(": ") || type;

  const signal = ((): Signal | undefined => {
    switch (type) {
      case "text":
        return part?.text ? { kind: "remark", text: part.text } : undefined;
      case "step_finish":
        return {
          kind: "usage",
          usage: {
            input: part?.tokens?.input ?? 0,
            output: part?.tokens?.output ?? 0,
            reasoning: part?.tokens?.reasoning ?? 0,
            cache_read: part?.tokens?.cache?.read ?? 0,
            cache_write: part?.tokens?.cache?.write ?? 0,
            cost: part?.cost ?? 0,
          },
        };
      case "tool_use":
        return part?.state?.status === "error"
          ? {
              kind: "tool_failed",
              tool: part.tool ?? "",
              error: text(part.state.error),
            }
          : undefined;
      case "retry":
        return { kind: "retrying", attempt: attempt ?? 0, error: message };
      case "error":
        return { kind: "error", message };
      default:
        return undefined;
    }
  })();

  return { session, signal };
}
