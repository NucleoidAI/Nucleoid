import { Worker } from "node:worker_threads";
import { AgentError, messageOf } from "../core/errors.ts";
import type { AgentEvent } from "./conductor.ts";

export interface HostSettings {
  readonly config: string;
  readonly directory: string;
  readonly home: string;
  readonly agent: string;
  readonly model: string;
  readonly reasoning: boolean;
}

export type HostRequest =
  { type: "prompt"; text: string } | { type: "close" } | { type: "stop" };

export type HostReport =
  | { type: "event"; event: AgentEvent }
  | { type: "stopped"; error: string | undefined };

const closeLimit = 5000;

const stopLimit = 1000;

const usageLimit = 5000;

export class HarnessHost {
  private readonly worker: Worker;
  private readonly ended = Promise.withResolvers<void>();
  private failure: AgentError | undefined;
  private turn: PromiseWithResolvers<void> | undefined;
  private usageReported: PromiseWithResolvers<void> | undefined;

  constructor(
    private readonly harness: string,
    worker: URL,
    settings: HostSettings,
    environment: NodeJS.ProcessEnv,
    private readonly observe: (event: AgentEvent) => void,
  ) {
    this.worker = new Worker(worker, {
      workerData: settings,
      env: environment,
      stdout: true,
      stderr: true,
    });
    this.worker.stdout.resume();
    this.worker.stderr.resume();

    this.worker.on("message", (report: HostReport) => {
      this.receive(report);
    });
    this.worker.on("error", (error: unknown) => {
      this.failure = new AgentError(
        `${this.harness} failed: ${messageOf(error)}`,
        { cause: error },
      );
    });
    this.worker.on("exit", () => {
      this.failure ??= new AgentError(
        `${this.harness} ended before the agent did`,
      );
      this.turn?.reject(this.failure);
      this.ended.resolve();
    });
  }

  async prompt(text: string): Promise<void> {
    if (this.failure) {
      throw this.failure;
    }
    this.turn = Promise.withResolvers<void>();
    this.send({ type: "prompt", text });
    await this.turn.promise;
  }

  async whenUsageReported(): Promise<void> {
    const reported = Promise.withResolvers<void>();
    this.usageReported = reported;
    const limit = setTimeout(() => {
      reported.resolve();
    }, usageLimit);
    await Promise.race([reported.promise, this.turn?.promise]).catch(
      () => undefined,
    );
    clearTimeout(limit);
  }

  stop(): void {
    this.send({ type: "stop" });
    this.terminateAfter(stopLimit);
  }

  async close(): Promise<void> {
    this.send({ type: "close" });
    this.terminateAfter(closeLimit);
    await this.ended.promise;
  }

  private terminateAfter(limit: number): void {
    const timer = setTimeout(() => {
      void this.worker.terminate();
    }, limit);
    void this.ended.promise.then(() => {
      clearTimeout(timer);
    });
  }

  private send(request: HostRequest): void {
    this.worker.postMessage(request);
  }

  private receive(report: HostReport): void {
    if (report.type === "event") {
      this.observe(report.event);
      if (report.event.type === "usage") {
        this.usageReported?.resolve();
      }
    } else if (report.error === undefined) {
      this.turn?.resolve();
    } else {
      this.turn?.reject(
        new AgentError(`${this.harness} failed: ${report.error}`),
      );
    }
  }
}
