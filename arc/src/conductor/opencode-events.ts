import type { OpenCodeEvent } from "@opencode/sdk";
import type { AgentEvent } from "./conductor.ts";

/** The types of OpenCode's events that show how the agent gets on. */
export const PROGRESS_EVENTS = [
  "session.text.ended",
  "session.step.ended",
  "session.tool.input.started",
  "session.tool.input.ended",
  "session.tool.success",
  "session.tool.failed",
  "session.retry.scheduled",
] as const satisfies readonly OpenCodeEvent["type"][];

/** What went wrong, as OpenCode words it: the kind of failure, then its message. */
export function describe(error: { type: string; message: string }): string {
  return [error.type, error.message].filter(Boolean).join(": ");
}

/** A tool call as the model wrote it: the tool's name and its arguments' text. */
interface Call {
  readonly tool: string;
  readonly arguments: string;
}

/** How often a call has ended the same way in a row, with the work as it stood. */
interface Repetition {
  readonly tool: string;
  /** Whether the call was refused; otherwise it was carried out. */
  readonly refused: boolean;
  readonly times: number;
}

/**
 * Reads the events of one OpenCode session as events of the run, and counts
 * how often the agent makes a call to no other end: one that is refused as
 * before, or one that is carried out and changes nothing.
 */
export class EventReader {
  /** The agent's calls, by their IDs: what follows on a call names only that. */
  private readonly calls = new Map<string, Call>();
  /** How each call last ended, and how often in a row it has ended that way. */
  private readonly repetitions = new Map<string, Repetition>();

  constructor(
    /** At which time the same call ends the same way the agent counts as repeating it. */
    private readonly repeats: number,
  ) {}

  /** Returns what an event means for the run; most mean nothing. */
  read(event: OpenCodeEvent): AgentEvent[] {
    switch (event.type) {
      case "session.text.ended":
        return event.data.text === ""
          ? []
          : [{ type: "remark", text: event.data.text }];
      case "session.step.ended": {
        const { tokens, cost } = event.data;
        return [
          {
            type: "usage",
            usage: {
              input: tokens.input,
              output: tokens.output,
              reasoning: tokens.reasoning,
              cache_read: tokens.cache.read,
              cache_write: tokens.cache.write,
              cost,
            },
          },
          ...this.repetition(),
        ];
      }
      case "session.tool.input.started":
        this.calls.set(event.data.id, {
          tool: event.data.name,
          arguments: "",
        });
        return [];
      case "session.tool.input.ended":
        this.calls.set(event.data.id, {
          tool: this.toolOf(event.data.id),
          arguments: event.data.text,
        });
        return [];
      case "session.tool.success": {
        const [answer] = event.data.content;
        const { ok, repeated } = verdict(
          answer.type === "text" ? answer.text : "",
        );
        this.count(event.data.id, ok === false, repeated === true);
        return [];
      }
      case "session.tool.failed":
        // OpenCode refused the call itself, whatever the work is. A call that
        // was cut off got no answer at all.
        if (event.data.error.type !== "aborted") {
          this.count(event.data.id, true, true);
        }
        return [
          {
            type: "tool_failed",
            tool: this.toolOf(event.data.id),
            error: event.data.error.message,
          },
        ];
      case "session.retry.scheduled":
        return [
          {
            type: "retrying",
            attempt: event.data.attempt,
            error: describe(event.data.error),
          },
        ];
      default:
        return [];
    }
  }

  private toolOf(id: string): string {
    return this.calls.get(id)?.tool ?? "";
  }

  /** Names a call by its tool and arguments, as another call like it would be. */
  private keyOf(id: string): string {
    return JSON.stringify(this.calls.get(id));
  }

  /**
   * Counts how a call ended: `refused`, or carried out. `unchanged` says that
   * the same call ended this way before with the work as it stands, so it
   * would end this way again. The count starts over when the work has changed
   * in between, or when the call ends the other way.
   */
  private count(id: string, refused: boolean, unchanged: boolean): void {
    const key: string = this.keyOf(id);
    const before: Repetition | undefined = this.repetitions.get(key);
    this.repetitions.set(key, {
      tool: this.toolOf(id),
      refused,
      times: unchanged && before?.refused === refused ? before.times + 1 : 1,
    });
  }

  /**
   * The call that has ended the same way too often, looked for when a step
   * ends. By then each of the step's calls has its answer and its usage is
   * counted, so the turn can end.
   */
  private repetition(): AgentEvent[] {
    const repeated: Repetition | undefined = [
      ...this.repetitions.values(),
    ].find(({ times }) => times >= this.repeats);
    return repeated ? [{ type: "repeated", ...repeated }] : [];
  }
}

/** What the workbench's answer says about the call. Another tool's answer need not be JSON. */
function verdict(answer: string): { ok?: unknown; repeated?: unknown } {
  try {
    return Object(JSON.parse(answer)) as { ok?: unknown; repeated?: unknown };
  } catch {
    return {};
  }
}
