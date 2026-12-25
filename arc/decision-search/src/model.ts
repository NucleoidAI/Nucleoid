import type { Json } from "./json.ts";

export interface YesNoQuestion {
  readonly type: "noul";
  readonly instructions?: Json;
  readonly criteria?: { readonly true?: Json; readonly false?: Json };
}

export interface ChoiceQuestion {
  readonly type: "choice";
  readonly instructions?: Json;
  readonly criteria: Readonly<Record<string, Json>>;
}

export type Question = YesNoQuestion | ChoiceQuestion;

export interface DecisionRequest {
  readonly state: Json;
  readonly questions: Readonly<Record<string, Question>>;
}

export interface YesNoAnswer {
  readonly type: "noul";
  readonly noul: number;
}

export interface ChoiceAnswer {
  readonly type: "choice";
  readonly choice: string;
  readonly probabilities?: Readonly<Record<string, number>>;
}

export interface Refusal {
  readonly type: "refusal";
}

export type Answer = YesNoAnswer | ChoiceAnswer | Refusal;

export interface Usage {
  readonly inputTokens?: number;
  readonly cost?: number;
}

export interface DecisionResponse {
  readonly answers: Readonly<Record<string, Answer>>;
  readonly usage?: Usage;
}

export interface DecideOptions {
  readonly signal?: AbortSignal;
}

export interface DecisionModel {
  decide(
    request: DecisionRequest,
    options?: DecideOptions,
  ): Promise<DecisionResponse>;
}
