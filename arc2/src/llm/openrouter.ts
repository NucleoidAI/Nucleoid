import { HTTPClient, OpenRouter } from "@openrouter/sdk";
import type { ChatResult } from "@openrouter/sdk/models";
import {
  ConnectionError,
  HTTPClientError,
  OpenRouterError,
  RequestTimeoutError,
  ResponseValidationError,
  SDKValidationError,
} from "@openrouter/sdk/models/errors";
import * as z from "zod";
import { rethrow, retry } from "../core/decorators/index.ts";
import { messageOf, ModelError, TransientModelError } from "../core/errors.ts";
import {
  models,
  type LanguageModel,
  type Message,
  type ModelContext,
} from "./model.ts";

const Options = z.strictObject({
  model: z.string().default("qwen/qwen4-35b-a3b"),
  temperature: z.number().default(0),
  top_p: z.number().default(1),
  top_k: z.number().default(1),
  seed: z.int().default(42),
  frequency_penalty: z.number().default(0),
  presence_penalty: z.number().default(0),
  reasoning: z.boolean().default(false),
  /** The provider slugs a request may be routed to. */
  providers: z.array(z.string()).min(1).default(["venice/fp8"]),
  allow_fallbacks: z.boolean().default(false),
  /**
   * How many requests one generation may take. Only failures that another
   * request may not repeat, such as a dropped connection, a timeout, a rate
   * limit or a 5XX response, are sent again. `1` keeps each generation to one
   * request.
   */
  attempts: z.int().min(1).default(1),
});

type Options = z.infer<typeof Options>;

/** Whether another request may succeed where this one failed. */
function transient(error: unknown): boolean {
  if (error instanceof ResponseValidationError) {
    return false;
  }
  if (error instanceof OpenRouterError) {
    const status: number = error.statusCode;
    return status === 408 || status === 429 || status >= 500;
  }
  return (
    error instanceof ConnectionError || error instanceof RequestTimeoutError
  );
}

function describe(
  error: OpenRouterError | HTTPClientError | SDKValidationError,
): string {
  if (error instanceof ResponseValidationError) {
    // OpenRouter reports an error raised during generation with status 200.
    const body = error.rawValue as { error?: { message?: unknown } } | null;
    return typeof body?.error?.message === "string"
      ? `OpenRouter error: ${body.error.message}`
      : `OpenRouter returned an invalid response: ${error.pretty()}\n\nResponse body: ${
          error.body
        }`;
  }
  if (error instanceof OpenRouterError) {
    return `OpenRouter request failed (${error.statusCode}): ${error.message}`;
  }
  // fetch() keeps the network reason, such as ENOTFOUND, in its own cause.
  const reason: unknown =
    error.cause instanceof Error ? error.cause.cause : undefined;
  return `OpenRouter request failed: ${error.message}${
    reason instanceof Error ? `: ${reason.message}` : ""
  }`;
}

/**
 * SDK errors hold the raw response, the request payload or the transport
 * error, so only their messages are rethrown, without the cause.
 */
function translate(error: unknown): unknown {
  if (
    error instanceof OpenRouterError ||
    error instanceof HTTPClientError ||
    error instanceof SDKValidationError
  ) {
    return transient(error)
      ? new TransientModelError(describe(error))
      : new ModelError(describe(error));
  }
  return error;
}

/** Chat completions through OpenRouter, pinned for repeatable answers. */
@models.register("openrouter", Options)
export class OpenRouterModel implements LanguageModel {
  constructor(
    private readonly context: ModelContext,
    private readonly options: Options,
  ) {}

  @retry<OpenRouterModel>({
    attempts: (model) => model.options.attempts,
    when: (error) => error instanceof TransientModelError,
  })
  async complete(messages: readonly Message[]): Promise<unknown> {
    const apiKey: string | undefined = process.env.OPENROUTER_API_KEY?.trim();
    if (!apiKey) {
      throw new ModelError("OPENROUTER_API_KEY is required");
    }

    const { data, cacheStatus } = await this.send(apiKey, messages);

    if (cacheStatus.toUpperCase() === "HIT") {
      throw new ModelError("OpenRouter returned a cached response");
    }

    const content: unknown = data.choices[0]?.message?.content;
    if (typeof content !== "string" || !content.trim()) {
      throw new ModelError("OpenRouter returned no text content");
    }

    const cached_tokens: number | undefined =
      data.usage?.promptTokensDetails?.cachedTokens;

    if (data.usage) {
      this.context.milestones.usage({
        prompt_tokens: data.usage.promptTokens,
        completion_tokens: data.usage.completionTokens,
        cached_tokens,
      });
    }

    if (cached_tokens !== 0) {
      this.context.milestones.promptCacheAlert({ cached_tokens });
    }

    try {
      return JSON.parse(content) as unknown;
    } catch (error) {
      throw new ModelError(
        `Failed to parse OpenRouter response as JSON: ${messageOf(error)} \n\nResponse content: ${content}`,
      );
    }
  }

  @rethrow(translate)
  private async send(
    apiKey: string,
    messages: readonly Message[],
  ): Promise<{ data: ChatResult; cacheStatus: string }> {
    let cacheStatus = "";
    const httpClient = new HTTPClient().addHook("response", (response) => {
      cacheStatus = response.headers.get("x-openrouter-cache-status") ?? "";
    });

    // The SDK retries 5XX responses and connection errors for up to an hour by
    // default, so its retries are disabled and `attempts` counts every request.
    const openrouter = new OpenRouter({
      apiKey,
      httpClient,
      retryConfig: { strategy: "none" },
    });

    const {
      model,
      temperature,
      top_p,
      top_k,
      seed,
      frequency_penalty,
      presence_penalty,
      reasoning,
      providers,
      allow_fallbacks,
    } = this.options;

    const data: ChatResult = await openrouter.chat.send(
      {
        chatRequest: {
          model,
          messages: [...messages],
          temperature,
          topP: top_p,
          topK: top_k,
          seed,
          frequencyPenalty: frequency_penalty,
          presencePenalty: presence_penalty,
          reasoning: { enabled: reasoning },
          responseFormat: { type: "json_object" },
          provider: {
            only: providers,
            allowFallbacks: allow_fallbacks,
          },
        },
      },
      { headers: { "X-OpenRouter-Cache": "false" } },
    );

    return { data, cacheStatus };
  }
}
