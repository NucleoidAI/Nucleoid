import { Worker } from "node:worker_threads";
import { AgentError, messageOf } from "../core/errors.ts";
import type { AgentEvent } from "./conductor.ts";

/** What the thread that hosts OpenCode works with. */
export interface HostSettings {
  /** The directory OpenCode reads its configuration and its agents from. */
  readonly config: string;
  /** The directory the agent works in. */
  readonly directory: string;
  /** The file OpenCode keeps its sessions in. */
  readonly database: string;
  readonly agent: string;
  /** The model, as OpenCode names it: `<provider>/<model>`. */
  readonly model: string;
}

/** What the run asks of the thread. */
export type HostRequest =
  /** Give the agent this message. */
  | { type: "prompt"; text: string }
  /** Let go of everything, so that the thread ends. */
  | { type: "close" };

/** What the thread tells the run. */
export type HostReport =
  | { type: "event"; event: AgentEvent }
  /** The agent stopped after a message, with an error unless it was done. */
  | { type: "stopped"; error: string | undefined };

/** How many milliseconds OpenCode may take to close before its thread is ended. */
const closeLimit = 5000;

const usageLimit = 5000;

/**
 * OpenCode, hosted by its SDK in a thread of this process. The thread has an
 * environment of its own, which is all that OpenCode sees of this process:
 * the SDK settles where it keeps its data and its temporary files as soon as
 * it is loaded, and reads every provider's key it finds.
 */
export class OpenCodeHost {
  private readonly worker: Worker;
  private readonly ended = Promise.withResolvers<void>();
  /** Why the thread can take no more messages, once it has ended. */
  private failure: AgentError | undefined;
  /** The message the agent is working on. */
  private turn: PromiseWithResolvers<void> | undefined;
  private usageReported: PromiseWithResolvers<void> | undefined;

  constructor(
    settings: HostSettings,
    environment: NodeJS.ProcessEnv,
    private readonly observe: (event: AgentEvent) => void,
  ) {
    this.worker = new Worker(new URL("./opencode-worker.ts", import.meta.url), {
      workerData: settings,
      env: environment,
      stdout: true,
      stderr: true,
    });
    // What the thread prints is not the run's output.
    this.worker.stdout.resume();
    this.worker.stderr.resume();

    this.worker.on("message", (report: HostReport) => {
      this.receive(report);
    });
    this.worker.on("error", (error: unknown) => {
      this.failure = new AgentError(`OpenCode failed: ${messageOf(error)}`, {
        cause: error,
      });
    });
    this.worker.on("exit", () => {
      this.failure ??= new AgentError("OpenCode ended before the agent did");
      this.turn?.reject(this.failure);
      this.ended.resolve();
    });
  }

  /**
   * Gives the agent a message and waits until it stops. Fails when OpenCode
   * could not carry the conversation on.
   */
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

  /** Ends the thread at once, whatever the agent is doing. */
  stop(): void {
    void this.worker.terminate();
  }

  /**
   * Ends the turn the agent is in, lets OpenCode finish what it is writing,
   * and waits until its thread has ended.
   */
  async close(): Promise<void> {
    const limit = setTimeout(() => {
      this.stop();
    }, closeLimit);
    this.send({ type: "close" });
    await this.ended.promise;
    clearTimeout(limit);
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
      this.turn?.reject(new AgentError(`OpenCode failed: ${report.error}`));
    }
  }
}
