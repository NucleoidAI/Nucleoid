import { Registry } from "../core/registry.ts";
import type { Milestones } from "../reporting/milestones.ts";

export interface Message {
  role: "system" | "assistant" | "user";
  content: string;
}

/** A chat model that answers with one JSON document. */
export interface LanguageModel {
  /** Sends the conversation and returns the parsed JSON of the answer. */
  complete(messages: readonly Message[]): Promise<unknown>;
}

export interface ModelContext {
  /** Where a model reports each call's token usage as the call returns. */
  readonly milestones: Pick<Milestones, "usage" | "promptCacheAlert">;
}

export const models = new Registry<LanguageModel, ModelContext>(
  "language model",
);
