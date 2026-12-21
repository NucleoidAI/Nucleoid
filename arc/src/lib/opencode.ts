import { modelEvents, response } from "./response.ts";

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
          temperature: 0,
          top_p: 1,
          top_k: 1,
          seed: 42,
          frequency_penalty: 0,
          presence_penalty: 0,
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
