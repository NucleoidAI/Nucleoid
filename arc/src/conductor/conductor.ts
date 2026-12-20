import { Registry } from "../core/registry.ts";
import type { Endpoint } from "../workbench/server.ts";

/** The tokens and cost of the agent's model requests, as its harness counts them. */
export interface AgentUsage {
  input: number;
  output: number;
  reasoning: number;
  cache_read: number;
  cache_write: number;
  /** In US dollars, as far as the harness knows the model's prices. */
  cost: number;
}

/**
 * What the agent's harness reports while the agent works. The agent's tool
 * calls are not among them: the workbench reports those itself.
 */
export type AgentEvent =
  /** The run waits for an agent that is started elsewhere to reach the workbench. */
  | { type: "awaiting"; endpoint: Endpoint }
  /** The harness opened a session, all that the model sees, under this name. */
  | { type: "session"; session: string }
  /** The agent received a message: the task, or a reminder to finish it. */
  | { type: "turn"; turn_number: number }
  /** Something the agent said beside its tool calls. */
  | { type: "remark"; text: string }
  /** One model request ended. */
  | { type: "usage"; usage: AgentUsage }
  /** The harness refused or failed a tool call before the workbench saw it. */
  | { type: "tool_failed"; tool: string; error: string }
  /**
   * The agent made the same call this many times to no other end: it was
   * `refused` each time, or it changed nothing. Its turn ends.
   */
  | { type: "repeated"; tool: string; times: number; refused: boolean }
  /** A model request failed and the harness is sending it again. */
  | { type: "retrying"; attempt: number; error: string }
  /** A turn ended without a prediction; another one follows. */
  | { type: "unfinished"; turn_number: number };

/** One puzzle for an agent to solve at a workbench. */
export interface Mission {
  readonly puzzle_id: string;
  /** Where the agent reaches the workbench. */
  readonly endpoint: Endpoint;
  /** Whether the agent has submitted its prediction. */
  finished(): boolean;
  /** Settles once the agent has submitted its prediction. */
  whenFinished(): Promise<void>;
  /**
   * The workbench's status document, for an agent that is told to go on. It
   * holds the work so far, for an agent that does not see it any more.
   */
  status(): unknown;
  observe(event: AgentEvent): void;
  /** Aborted when the run must stop before the agent is done. */
  readonly signal: AbortSignal;
}

/** Who managed the flow, as the run's header and log name it. */
export interface AgentIdentity {
  conductor: string;
  agent: string;
  model: string;
}

/**
 * Hands a puzzle to an agent, which decides step by step which workbench
 * operation comes next, and stays with it until it has submitted a
 * prediction. A conductor displays nothing: it reports events.
 */
export interface Conductor {
  readonly identity: AgentIdentity;
  /** Fails with an `AgentError` when the agent ends without a prediction. */
  conduct(mission: Mission): Promise<void>;
}

export interface ConductorContext {
  /** The project directory that relative paths in options start from. */
  readonly root: string;
}

export const conductors = new Registry<Conductor, ConductorContext>(
  "conductor",
);
