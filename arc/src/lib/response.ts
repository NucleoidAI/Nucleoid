import { EventEmitter } from "node:events";
import { z } from "zod";

const jsonObject = z.looseObject({});

export class InvalidJSON extends Error {
  constructor(
    message: string,
    readonly actual: "empty" | "malformed" | "not_object"
  ) {
    super(message);
  }
}

export const modelEvents = new EventEmitter<{
  opencode_start: [operation: string, model: string];
  opencode_finish: [outcome: "completed" | "failed"];
  instantiating: [instance_name: string, attempt: number];
  implementation_rejected: [
    instance_name: string,
    attempt: number,
    limit: number,
    reason: string
  ];
  usage: [
    prompt_tokens?: number,
    completion_tokens?: number,
    cached_tokens?: number
  ];
}>();

export function response({
  name,
  cacheStatus,
  content,
  prompt_tokens,
  completion_tokens,
  cached_tokens,
}: {
  readonly name: "OpenCode" | "OpenRouter";
  readonly cacheStatus: string;
  readonly content: unknown;
  readonly prompt_tokens?: number;
  readonly completion_tokens?: number;
  readonly cached_tokens?: number;
}) {
  if (cacheStatus.toUpperCase() === "HIT") {
    throw new Error(`${name} returned a cached response`);
  }
  if (typeof content !== "string" || !content.trim()) {
    throw new InvalidJSON(`${name} returned no text content`, "empty");
  }

  modelEvents.emit("usage", prompt_tokens, completion_tokens, cached_tokens);

  let result;
  try {
    result = JSON.parse(content);
  } catch (error) {
    const message: string = `Failed to parse ${name} response as JSON`;
    throw new InvalidJSON(
      name === "OpenCode"
        ? message
        : `${message}: ${error.message} \n\nResponse content: ${content}`,
      "malformed"
    );
  }

  if (!jsonObject.safeParse(result).success) {
    throw new InvalidJSON(
      `${name} response must be a JSON object`,
      "not_object"
    );
  }
  return result;
}
