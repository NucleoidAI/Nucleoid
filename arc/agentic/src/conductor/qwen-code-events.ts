import type {
  SDKAssistantMessage,
  SDKMessage,
  SDKPartialAssistantMessage,
  SDKUserMessage,
} from "@qwen-code/sdk";
import * as z from "zod";
import type { AgentEvent } from "./conductor.ts";
import { ChainOfThought } from "./reasoning.ts";

export interface Pricing {
  readonly inputPerMillionTokens: number;
  readonly cachedInputPerMillionTokens?: number | undefined;
  readonly outputPerMillionTokens: number;
}

const Retry = z.object({ attempt: z.number(), reason: z.string() });

export class EventReader {
  private requests = 0;
  private readonly calls = new Map<string, string>();
  private readonly thought = new ChainOfThought();

  constructor(
    private readonly steps: number,
    private readonly pricing: Pricing | undefined,
  ) {}

  get exhausted(): boolean {
    return this.requests >= this.steps && this.calls.size === 0;
  }

  begin(): void {
    this.requests = 0;
    this.calls.clear();
  }

  read(message: SDKMessage): AgentEvent[] {
    switch (message.type) {
      case "stream_event":
        return this.readProgress(message);
      case "assistant":
        return this.readAnswer(message);
      case "user":
        return this.readResults(message);
      case "system":
        return message.subtype === "retry" ? readRetry(message.data) : [];
      default:
        return [];
    }
  }

  private readProgress({ event }: SDKPartialAssistantMessage): AgentEvent[] {
    return event.type === "content_block_delta" &&
      event.delta.type === "thinking_delta"
      ? this.thought.read(event.delta.thinking)
      : this.thought.end();
  }

  private readAnswer({
    message: { content, usage },
  }: SDKAssistantMessage): AgentEvent[] {
    const events: AgentEvent[] = [];
    for (const part of content) {
      if (part.type === "text" && part.text !== "") {
        events.push({ type: "remark", text: part.text });
      } else if (part.type === "tool_use") {
        this.calls.set(part.id, part.name);
      }
    }

    const { input_tokens, output_tokens } = usage;
    if (input_tokens + output_tokens > 0) {
      this.requests += 1;
      const cache_read: number = usage.cache_read_input_tokens ?? 0;
      const input: number = input_tokens - cache_read;
      events.push({
        type: "usage",
        usage: {
          input,
          output: output_tokens,
          reasoning: 0,
          cache_read,
          cache_write: usage.cache_creation_input_tokens ?? 0,
          cost: this.price(input, cache_read, output_tokens),
        },
      });
    }
    return events;
  }

  private price(input: number, cached: number, output: number): number {
    if (!this.pricing) {
      return 0;
    }
    const {
      inputPerMillionTokens,
      cachedInputPerMillionTokens = inputPerMillionTokens,
      outputPerMillionTokens,
    } = this.pricing;
    return (
      (input * inputPerMillionTokens +
        cached * cachedInputPerMillionTokens +
        output * outputPerMillionTokens) /
      1_000_000
    );
  }

  private readResults({ message: { content } }: SDKUserMessage): AgentEvent[] {
    const events: AgentEvent[] = [];
    for (const part of typeof content === "string" ? [] : content) {
      if (part.type !== "tool_result") {
        continue;
      }
      const tool: string = this.calls.get(part.tool_use_id) ?? "";
      this.calls.delete(part.tool_use_id);
      if (part.is_error) {
        events.push({
          type: "tool_failed",
          tool,
          error:
            typeof part.content === "string"
              ? part.content
              : JSON.stringify(part.content),
        });
      }
    }
    return events;
  }
}

function readRetry(data: unknown): AgentEvent[] {
  const retry = Retry.safeParse(data);
  return retry.success
    ? [
        {
          type: "retrying",
          attempt: retry.data.attempt,
          error: retry.data.reason,
        },
      ]
    : [];
}
