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
  /** At which time the same call ends the same way in one session the turn ends. */
  readonly repeats: number;
}

/**
 * How a turn ended: the agent stopped by itself, or it was stopped because it
 * repeated a call that was refused or changed nothing.
 */
export type Ending = "stopped" | "repeated";

/** What the run asks of the thread. */
export type HostRequest =
  /**
   * Give the agent this message. A fresh one opens a session of its own, in
   * which the model sees nothing of the sessions before it.
   */
  | { type: "prompt"; text: string; fresh: boolean }
  /** Let go of everything, so that the thread ends. */
  | { type: "close" };

/** What the thread tells the run. */
export type HostReport =
  | { type: "event"; event: AgentEvent }
  /** The turn that a message began is over. */
  | { type: "ended"; ending: Ending }
  /** OpenCode could not carry the turn on. */
  | { type: "failed"; error: string };

/** How many milliseconds OpenCode may take to close before its thread is ended. */
const closeLimit = 5000;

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
  private turn: PromiseWithResolvers<Ending> | undefined;

  constructor(
    settings: HostSettings,
    environment: NodeJS.ProcessEnv,
    private readonly observe: (event: AgentEvent) => void,
  ) {
    this.worker = new Worker(new URL("./opencode-worker.ts", import.meta.url), {
      workerData: settings,
      env: environment,
      // The project's own tsx, whatever started this process: the one an IDE
      // brings along may be too old to reach a thread.
      execArgv: ["--import", import.meta.resolve("tsx")],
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
   * Gives the agent a message, in a fresh session or in the one it is in, and
   * waits until its turn is over. Fails when OpenCode could not carry the
   * turn on.
   */
  async prompt(text: string, fresh: boolean): Promise<Ending> {
    if (this.failure) {
      throw this.failure;
    }
    this.turn = Promise.withResolvers<Ending>();
    this.send({ type: "prompt", text, fresh });
    return this.turn.promise;
  }

  /** Ends the thread at once, whatever the agent is doing. */
  stop(): void {
    void this.worker.terminate();
  }

  /** Lets OpenCode finish what it is writing, and waits until its thread has ended. */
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
    switch (report.type) {
      case "event":
        this.observe(report.event);
        break;
      case "ended":
        this.turn?.resolve(report.ending);
        break;
      case "failed":
        this.turn?.reject(new AgentError(`OpenCode failed: ${report.error}`));
        break;
    }
  }
}
