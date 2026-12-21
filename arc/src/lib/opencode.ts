import { z } from "zod";
import { modelEvents, response } from "./response.ts";

const sampling = {
  temperature: 0,
  top_p: 1,
  top_k: 1,
  seed: 42,
  frequency_penalty: 0,
  presence_penalty: 0,
};

async function model() {
  const selected: string =
    process.env.ARC_OPENCODE_MODEL ?? "openrouter/qwen/qwen4-35b-a3b";
  const match = /^(opencode|openrouter)\/([^\s/]+(?:\/[^\s/]+)*)$/.exec(
    selected
  );
  if (!match) {
    throw new Error(
      "ARC_OPENCODE_MODEL must be opencode/<model> or openrouter/<model>"
    );
  }

  const [, provider, id] = match;
  const key: string =
    provider === "opencode" ? "OPENCODE_API_KEY" : "OPENROUTER_API_KEY";
  const apiKey: string = process.env[key]?.trim();
  if (!apiKey) {
    throw new Error(`${key} is required`);
  }

  if (provider === "opencode") {
    const { opencode } = await import("@opencode/ai/providers/opencode");
    return opencode({ apiKey }).model(id);
  }

  const { openrouter } = await import("@opencode/ai/providers/openrouter");
  return openrouter({
    apiKey,
    headers: { "X-OpenRouter-Cache": "false" },
    body: {
      reasoning: { enabled: false },
      provider: { only: ["venice/fp8"], allow_fallbacks: false },
    },
  }).model(id);
}

export async function generate({
  operation = "Generating JSON",
  messages = [],
}) {
  const selected = await model();
  const { ai, Message, AIError } = await import("@opencode/ai");
  let cacheStatus = "";
  let outcome: "completed" | "failed" = "failed";
  modelEvents.emit(
    "opencode_start",
    operation,
    `${selected.provider}/${selected.id}`
  );
  try {
    const { message, usage, finish } = await ai.generate({
      model: selected,
      messages,
      http: {
        body: {
          messages,
          ...sampling,
          response_format: { type: "json_object" },
        },
        fetch: async (input, init) => {
          const result = await fetch(input, { ...init, redirect: "error" });
          cacheStatus = result.headers.get("x-openrouter-cache-status") ?? "";
          return result;
        },
      },
    });

    if (finish.reason !== "stop" || Message.toolCalls(message).length) {
      throw new Error(`OpenCode generation failed: ${finish.reason}`);
    }

    const result = response({
      name: "OpenCode",
      cacheStatus,
      content: Message.text(message),
      prompt_tokens: usage?.inputTokens,
      completion_tokens: usage?.outputTokens,
      cached_tokens: usage?.cacheReadInputTokens,
    });
    outcome = "completed";
    return result;
  } catch (error: unknown) {
    if (error instanceof AIError) {
      const status: string = error.status ? ` (${error.status})` : "";
      throw new Error(`OpenCode request failed${status}: ${error.message}`);
    }
    throw error;
  } finally {
    modelEvents.emit("opencode_finish", outcome);
  }
}

const IMPLEMENTATION_ATTEMPTS = 3;
const implementationInput = z.strictObject({
  implementation: z.string().regex(/\S/),
});

function argumentIssue(input: unknown) {
  const path = ["implementation"];
  const object = z.looseObject({}).safeParse(input);
  if (!object.success) {
    return {
      code: "invalid_json",
      path,
      expected: "json_object",
      actual: input === undefined ? "malformed" : "not_object",
    };
  }
  const { implementation } = object.data;
  if (typeof implementation === "string" && implementation.trim()) {
    return {
      code: "invalid_field",
      path: [],
      expected: ["implementation"],
      actual: "extra_fields",
    };
  }
  let actual: string | null = typeof implementation;
  if (implementation === undefined) actual = "missing";
  if (implementation === null) actual = null;
  if (Array.isArray(implementation)) actual = "array";
  if (typeof implementation === "string") actual = "blank";
  return { code: "invalid_field", path, expected: "nonempty_string", actual };
}

function toolHistory(
  messages,
  attempts: number,
  malformed: ReadonlyMap<number, string>
) {
  const history = messages.filter(
    ({ role, tool_calls }) => role === "tool" || tool_calls
  );
  if (history.length !== attempts * 2) {
    throw new Error("Incomplete OpenCode tool history");
  }
  for (let i: number = 0; i < attempts; i++) {
    const { tool_calls } = history[2 * i];
    const result = history[2 * i + 1];
    if (tool_calls.length !== 1 || tool_calls[0].id !== result.tool_call_id) {
      throw new Error("Mismatched OpenCode tool result");
    }
    history[2 * i] = { role: "assistant", content: null, tool_calls };
    const error = malformed.get(i + 1);
    if (error) {
      tool_calls[0].function.arguments = "{}";
      result.content = error;
    }
  }
  return history;
}

export async function implement({
  operation,
  messages = [],
  instance_name,
  validate,
}) {
  const selected = await model();
  const { ai, tool, AIError } = await import("@opencode/ai");
  const malformed = new Map<number, string>();
  const calls: { readonly name: string; readonly input?: unknown }[] = [];
  let attempt: number = 0;
  let active: boolean = false;
  let cacheStatus: string = "";
  let reason: string;
  let accepted:
    | {
        readonly implementation: string;
        readonly input_value: Record<string, unknown>;
      }
    | undefined;

  function reject({ issues, diagnostic = undefined }) {
    reason = diagnostic
      ? `Nucleoid ${JSON.stringify(diagnostic)}`
      : issues
          .map(({ code, path, expected, actual }) => {
            if (code === "grid_mismatch") return "grid differs from input crop";
            if (path[1]) return `${path[1]} ${actual} ≠ ${expected}`;
            return `${code} (expected ${expected}, got ${actual})`;
          })
          .join(" · ");
    return {
      error: "invalid_implementation",
      instance_name,
      attempt,
      issues,
      diagnostic,
    };
  }

  const validator = tool({
    name: "validate_instance",
    description:
      "Validate one Nucleoid implementation against the input object. Correct rejected code and call again.",
    input: implementationInput,
    execute: async ({ implementation }) => {
      const result = await validate(implementation, attempt);
      if (!result.accepted) return reject(result);
      accepted = result.accepted;
      return { accepted: true };
    },
  });
  const events = ai.loop({
    model: selected,
    messages,
    cache: "none",
    tools: [validator],
    toolChoice: {
      type: "tool",
      name: validator.name,
      disableParallelToolUse: true,
    },
    http: {
      body: {
        ...sampling,
        tool_choice: { type: "function", function: { name: validator.name } },
      },
      fetch: async (input, init) => {
        if (active || accepted || attempt >= IMPLEMENTATION_ATTEMPTS) {
          throw new Error("Unexpected OpenCode implementation request");
        }
        const body = await new Request(input, init).json();
        const history = toolHistory(body.messages, attempt, malformed);
        body.messages = [...messages, ...history];
        attempt++;
        active = true;
        calls.length = 0;
        modelEvents.emit(
          "opencode_start",
          operation,
          `${selected.provider}/${selected.id}`
        );
        const result = await fetch(input, {
          ...init,
          body: JSON.stringify(body),
          redirect: "error",
        });
        cacheStatus = result.headers.get("x-openrouter-cache-status") ?? "";
        return result;
      },
    },
  });

  try {
    for await (const event of events) {
      if (event.type === "tool-call" || event.type === "tool-input-error") {
        calls.push(event);
      }
      if (event.type === "step-finish") {
        const { usage } = event;
        modelEvents.emit(
          "usage",
          usage?.inputTokens,
          usage?.outputTokens,
          usage?.cacheReadInputTokens
        );
        if (cacheStatus.toUpperCase() === "HIT") {
          throw new Error("OpenCode returned a cached response");
        }
        if (
          event.reason !== "tool-calls" ||
          calls.length !== 1 ||
          calls[0].name !== validator.name
        ) {
          throw new Error(
            `OpenCode must call ${validator.name} exactly once for ${instance_name}`
          );
        }
      }
      if (event.type !== "tool-result") continue;
      if (event.result.type === "error") {
        const { input } = calls[0];
        if (implementationInput.safeParse(input).success) {
          throw new Error(`Nucleoid validation failed for ${instance_name}`);
        }
        const error = reject({ issues: [argumentIssue(input)] });
        malformed.set(attempt, JSON.stringify(error));
      }
      active = false;
      modelEvents.emit("opencode_finish", accepted ? "completed" : "failed");
      if (accepted) return accepted;
      modelEvents.emit(
        "implementation_rejected",
        instance_name,
        attempt,
        IMPLEMENTATION_ATTEMPTS,
        reason
      );
      if (attempt === IMPLEMENTATION_ATTEMPTS) {
        throw new Error(
          `Implementation for ${instance_name} failed after ${attempt} attempts: ${reason}`
        );
      }
    }
    throw new Error(`OpenCode did not validate ${instance_name}`);
  } catch (error: unknown) {
    if (error instanceof AIError) {
      const status: string = error.status ? ` (${error.status})` : "";
      throw new Error(`OpenCode request failed${status}`);
    }
    throw error;
  } finally {
    if (active) modelEvents.emit("opencode_finish", "failed");
  }
}
