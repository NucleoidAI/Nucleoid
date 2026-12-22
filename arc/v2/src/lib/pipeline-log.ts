import { AsyncLocalStorage } from "node:async_hooks";
import { exceptionOf, RunLog } from "./run-log.ts";

export const pipeline = new AsyncLocalStorage();

export function currentLog() {
  const log = pipeline.getStore();
  return log instanceof PipelineLog ? log : undefined;
}

export class PipelineLog extends RunLog {
  private readonly attempts: object[] = [];
  private tests: {
    test_input_matrix: number[][];
    test_instances: object[];
    result_matrix?: number[][];
  }[] = [];
  private active?: {
    phase: "learning" | "prediction";
    pair_number: number;
    attempt_number: number;
    dataset: { input_matrix: number[][]; instances?: object[] };
    instances: object[];
  };

  puzzle(train: object, inputs: number[][][]): void {
    this.tests = inputs.map((test_input_matrix) => ({
      test_input_matrix,
      test_instances: [],
    }));
    this.checkpoint("preview", {
      train,
      attempts: this.attempts,
      ...this.predictions(),
    });
  }

  private predictions() {
    return this.tests.length === 1 ? this.tests[0] : { tests: this.tests };
  }

  attempt(
    phase: "learning" | "prediction",
    pair_number: number,
    attempt_number: number,
    input_matrix: number[][],
  ): void {
    this.active = {
      phase,
      pair_number,
      attempt_number,
      dataset: { input_matrix },
      instances: [],
    };
    if (phase === "prediction") {
      this.tests[pair_number - 1].test_instances = this.active.instances;
    }
    this.event(
      "segment",
      { phase, pair_number, attempt_number },
      {
        current_attempt: this.active,
        ...this.predictions(),
      },
    );
  }

  segmented(instances: object[]): void {
    if (this.active) this.active.dataset.instances = instances;
    this.checkpoint("encode");
  }

  encoded(instance: object): void {
    this.active?.instances.push(instance);
    this.checkpoint("encoded");
  }

  executed(instances: object[]): void {
    if (!this.active) return;
    const { phase, pair_number, attempt_number } = this.active;
    if (phase === "prediction") {
      this.tests[pair_number - 1].test_instances = [...instances];
    }
    this.active = undefined;
    this.event(
      "executed",
      { phase, pair_number, attempt_number, instances },
      {
        current_attempt: undefined,
        ...this.predictions(),
      },
    );
  }

  rejected(cause: unknown, feedback?: object): void {
    if (!this.active) return;
    const exception = exceptionOf(cause);
    this.attempts.push({
      ...this.active,
      stage: this.stage,
      status: "REJECTED",
      error: feedback ?? exception.message,
      exception,
    });
    this.active = undefined;
    this.checkpoint(this.stage, { current_attempt: undefined });
  }

  rendered(test: number, index: number, drawing: object): void {
    this.tests[test - 1].test_instances[index] = drawing;
    this.checkpoint("render");
  }

  prediction(test: number, result_matrix: number[][]): void {
    this.tests[test - 1].result_matrix = result_matrix;
    this.checkpoint("prediction", this.predictions());
  }

  override fail(error: unknown): void {
    this.rejected(error);
    super.fail(error);
  }
}
