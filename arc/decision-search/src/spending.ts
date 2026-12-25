import type { Usage } from "./model.ts";

export interface Spending {
  readonly requests: number;
  readonly inputTokens: number | undefined;
  readonly cost: number | undefined;
}

export const NOTHING: Spending = {
  requests: 0,
  inputTokens: undefined,
  cost: undefined,
};

function sum(
  first: number | undefined,
  second: number | undefined,
): number | undefined {
  if (first === undefined) return second;
  return second === undefined ? first : first + second;
}

export function spent(usage: Usage | undefined): Spending {
  return { requests: 1, inputTokens: usage?.inputTokens, cost: usage?.cost };
}

export function combine(parts: readonly Spending[]): Spending {
  return parts.reduce(
    (total, part): Spending => ({
      requests: total.requests + part.requests,
      inputTokens: sum(total.inputTokens, part.inputTokens),
      cost: sum(total.cost, part.cost),
    }),
    NOTHING,
  );
}
