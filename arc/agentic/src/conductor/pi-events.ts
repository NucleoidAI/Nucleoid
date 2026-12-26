import type { AgentSessionEvent } from "@earendil-works/pi-coding-agent";
import type { AgentEvent } from "./conductor.ts";
import { ChainOfThought } from "./reasoning.ts";

type Message = Extract<AgentSessionEvent, { type: "message_end" }>["message"];

type AssistantMessage = Extract<Message, { role: "assistant" }>;

export class EventReader {
  private readonly thought = new ChainOfThought();

  read(event: AgentSessionEvent): AgentEvent[] {
    switch (event.type) {
      case "message_update":
        return event.assistantMessageEvent.type === "thinking_delta"
          ? this.thought.read(event.assistantMessageEvent.delta)
          : this.thought.end();
      case "message_end":
        return event.message.role === "assistant"
          ? [...this.thought.end(), ...readAnswer(event.message)]
          : [];
      case "tool_execution_end":
        return event.isError
          ? [
              {
                type: "tool_failed",
                tool: event.toolName,
                error: textOf(event.result as { content: AssistantContent }),
              },
            ]
          : [];
      case "auto_retry_start":
        return [
          {
            type: "retrying",
            attempt: event.attempt + 1,
            error: event.errorMessage,
          },
        ];
      default:
        return [];
    }
  }
}

type AssistantContent = readonly { type: string; text?: string }[];

function textOf({ content }: { content: AssistantContent }): string {
  return content.map(({ text }) => text ?? "").join("\n");
}

function readAnswer({ content, usage }: AssistantMessage): AgentEvent[] {
  const remarks: AgentEvent[] = content.flatMap((part) =>
    part.type === "text" && part.text !== ""
      ? [{ type: "remark", text: part.text }]
      : [],
  );
  if (usage.totalTokens === 0) {
    return remarks;
  }
  const reasoning: number = usage.reasoning ?? 0;
  return [
    ...remarks,
    {
      type: "usage",
      usage: {
        input: usage.input,
        output: usage.output - reasoning,
        reasoning,
        cache_read: usage.cacheRead,
        cache_write: usage.cacheWrite,
        cost: usage.cost.total,
      },
    },
  ];
}
