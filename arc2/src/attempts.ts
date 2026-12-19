import { messageOf } from "./core/errors.ts";
import type { Attempt } from "./domain/model.ts";

/**
 * The attempts of one phase. A phase has a budget of attempts that everything
 * in it shares: the training pairs draw on one budget, so a rejected attempt
 * on one pair leaves fewer for the next. The attempt that uses up the budget
 * is not recorded; its failure ends the run.
 */
export class AttemptLedger {
  /** The rejected attempts, oldest first. */
  readonly rejected: Attempt[] = [];

  private current: Attempt | undefined;

  constructor(private readonly limit: number) {}

  /** How many attempts may still start. */
  get remaining(): number {
    return this.limit - this.rejected.length;
  }

  /** The number of the attempt that is open, or opens next, counted from 1. */
  get number(): number {
    return this.rejected.length + 1;
  }

  /** Opens an attempt, which the caller fills in as it goes. */
  open(): Attempt {
    this.current = {
      dataset: {
        input_matrix: undefined,
        instances: undefined,
      },
      status: undefined,
      error: undefined,
    };
    return this.current;
  }

  /** Records the open attempt as rejected and returns what to show of it. */
  reject(error: unknown): { attempt_number: number; error: string } {
    if (!this.current) {
      throw new Error("No attempt is open");
    }
    const attempt: Attempt = this.current;
    const attempt_number: number = this.number;
    const message: string = messageOf(error);

    attempt.status = "REJECTED";
    attempt.error = message;
    this.rejected.push(attempt);
    this.current = undefined;

    return { attempt_number, error: message };
  }
}
