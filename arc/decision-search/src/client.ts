import * as z from "zod";
import { DecisionSearchError } from "./errors.ts";
import type { Json } from "./json.ts";
import type {
  Answer,
  DecideOptions,
  DecisionModel,
  DecisionRequest,
  DecisionResponse,
  Usage,
} from "./model.ts";

export const OPENROUTER_DECISIONS_URL =
  "https://openrouter.ai/api/v1/decisions";
export const SYSTEM_ONE_PATH = "v1/systemone";
export const DEFAULT_RETRIES = 2;
export const DEFAULT_TIMEOUT = 60_000;

const BACKOFF = 500;
const MILLISECONDS = 1000;
const SUCCESS = 200;
const REDIRECTION = 300;
const TOO_MANY_REQUESTS = 429;
const SERVER_ERROR = 500;
const REASON_LENGTH = 300;

const AnswerSchema = z.discriminatedUnion("type", [
  z.object({ type: z.literal("noul"), noul: z.number() }),
  z.object({
    type: z.literal("choice"),
    choice: z.string(),
    probabilities: z.record(z.string(), z.number()).optional(),
  }),
  z.object({ type: z.literal("refusal") }),
]);

const ResponseSchema = z.object({
  answers: z.record(z.string(), AnswerSchema),
  usage: z
    .object({
      input_tokens: z.number().optional(),
      cost: z.number().nullish(),
    })
    .optional(),
});

const FailureSchema = z.object({
  error: z.object({ message: z.string() }),
});

type Decoded = z.infer<typeof ResponseSchema>;

export interface ClientSettings {
  readonly url: string;
  readonly model: string;
  readonly apiKey?: string;
  readonly headers?: Readonly<Record<string, string>>;
  readonly body?: Readonly<Record<string, Json>>;
  readonly retries?: number;
  readonly timeout?: number;
  readonly fetch?: typeof fetch;
}

export interface OpenRouterSettings extends Omit<ClientSettings, "url"> {
  readonly apiKey: string;
  readonly url?: string;
}

interface Rejection {
  readonly failure: DecisionSearchError;
  readonly retry: boolean;
  readonly wait: number | undefined;
}

function decode(text: string): unknown {
  try {
    return JSON.parse(text) as unknown;
  } catch {
    return undefined;
  }
}

function reasonOf(text: string): string {
  const failure = FailureSchema.safeParse(decode(text));
  return failure.success
    ? failure.data.error.message
    : text.slice(0, REASON_LENGTH);
}

function retryAfter(header: string | null): number | undefined {
  const seconds = Number(header);
  return header !== null && Number.isFinite(seconds) && seconds >= 0
    ? seconds * MILLISECONDS
    : undefined;
}

function answerOf(answer: Decoded["answers"][string]): Answer {
  if (answer.type !== "choice") return answer;
  const { type, choice, probabilities } = answer;
  return probabilities === undefined
    ? { type, choice }
    : { type, choice, probabilities };
}

function usageOf(usage: Decoded["usage"]): Usage {
  const inputTokens = usage?.input_tokens;
  const cost = usage?.cost ?? undefined;
  return {
    ...(inputTokens === undefined ? {} : { inputTokens }),
    ...(cost === undefined ? {} : { cost }),
  };
}

function responseOf({ answers, usage }: Decoded): DecisionResponse {
  return {
    answers: Object.fromEntries(
      Object.entries(answers).map(([id, answer]): [string, Answer] => [
        id,
        answerOf(answer),
      ]),
    ),
    usage: usageOf(usage),
  };
}

function pause(
  milliseconds: number,
  signal: AbortSignal | undefined,
): Promise<void> {
  return new Promise((resolve, reject) => {
    const stop = (): void => {
      clearTimeout(timer);
      reject(
        signal?.reason instanceof Error
          ? signal.reason
          : new DecisionSearchError("request", "The search was aborted"),
      );
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", stop);
      resolve();
    }, milliseconds);
    if (signal?.aborted) stop();
    else signal?.addEventListener("abort", stop, { once: true });
  });
}

export class DecisionsClient implements DecisionModel {
  private readonly url: string;
  private readonly model: string;
  private readonly headers: Readonly<Record<string, string>>;
  private readonly body: Readonly<Record<string, Json>>;
  private readonly retries: number;
  private readonly timeout: number;
  private readonly send: typeof fetch;

  constructor(settings: ClientSettings) {
    const retries = settings.retries ?? DEFAULT_RETRIES;
    const timeout = settings.timeout ?? DEFAULT_TIMEOUT;
    if (!Number.isInteger(retries) || retries < 0) {
      throw new DecisionSearchError(
        "configuration",
        "The retries must be an integer of 0 or more",
      );
    }
    if (!(timeout > 0)) {
      throw new DecisionSearchError(
        "configuration",
        "The timeout must be positive",
      );
    }
    this.url = settings.url;
    this.model = settings.model;
    this.headers = {
      "content-type": "application/json",
      ...(settings.apiKey === undefined
        ? {}
        : { authorization: `Bearer ${settings.apiKey}` }),
      ...settings.headers,
    };
    this.body = settings.body ?? {};
    this.retries = retries;
    this.timeout = timeout;
    this.send = settings.fetch ?? ((input, init) => fetch(input, init));
  }

  async decide(
    request: DecisionRequest,
    options: DecideOptions = {},
  ): Promise<DecisionResponse> {
    const { signal } = options;
    const body = JSON.stringify({
      ...this.body,
      model: this.model,
      state: request.state,
      questions: request.questions,
    });
    let outcome = await this.attempt(body, signal);
    for (
      let retry = 1;
      retry <= this.retries && "failure" in outcome && outcome.retry;
      retry++
    ) {
      await pause(outcome.wait ?? BACKOFF * 2 ** (retry - 1), signal);
      outcome = await this.attempt(body, signal);
    }
    if ("failure" in outcome) throw outcome.failure;
    return outcome;
  }

  private async attempt(
    body: string,
    signal: AbortSignal | undefined,
  ): Promise<DecisionResponse | Rejection> {
    const limit = AbortSignal.timeout(this.timeout);
    let status: number;
    let text: string;
    let wait: number | undefined;
    try {
      const response = await this.send(this.url, {
        method: "POST",
        headers: this.headers,
        body,
        signal: signal === undefined ? limit : AbortSignal.any([signal, limit]),
      });
      status = response.status;
      wait = retryAfter(response.headers.get("retry-after"));
      text = await response.text();
    } catch (cause) {
      signal?.throwIfAborted();
      return {
        failure: new DecisionSearchError(
          "request",
          "The decision model could not be reached",
          { cause },
        ),
        retry: true,
        wait: undefined,
      };
    }
    if (status < SUCCESS || status >= REDIRECTION) {
      return {
        failure: new DecisionSearchError(
          "request",
          `The decision model answered ${status}: ${reasonOf(text)}`,
          { status },
        ),
        retry: status === TOO_MANY_REQUESTS || status >= SERVER_ERROR,
        wait,
      };
    }
    const decoded = ResponseSchema.safeParse(decode(text));
    if (!decoded.success) {
      return {
        failure: new DecisionSearchError(
          "response",
          "The decision model's answer is not a decisions response",
          { status, cause: decoded.error },
        ),
        retry: false,
        wait: undefined,
      };
    }
    return responseOf(decoded.data);
  }
}

export function openRouter(settings: OpenRouterSettings): DecisionsClient {
  return new DecisionsClient({ url: OPENROUTER_DECISIONS_URL, ...settings });
}

export function systemOne(settings: ClientSettings): DecisionsClient {
  const base = settings.url.endsWith("/") ? settings.url : `${settings.url}/`;
  return new DecisionsClient({
    ...settings,
    url: new URL(SYSTEM_ONE_PATH, base).href,
  });
}
