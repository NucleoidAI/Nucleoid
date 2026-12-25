export type FailureCode = "configuration" | "request" | "response";

export interface FailureDetails {
  readonly status?: number;
  readonly cause?: unknown;
}

export class DecisionSearchError extends Error {
  readonly code: FailureCode;
  readonly status: number | undefined;

  constructor(
    code: FailureCode,
    message: string,
    details: FailureDetails = {},
  ) {
    super(message, { cause: details.cause });
    this.name = "DecisionSearchError";
    this.code = code;
    this.status = details.status;
  }
}

export function positiveInteger(value: number, name: string): number {
  if (!Number.isInteger(value) || value < 1) {
    throw new DecisionSearchError(
      "configuration",
      `${name} must be a positive integer`,
    );
  }
  return value;
}
