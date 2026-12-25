import type { Routine } from "../domain/model.ts";

/** The operations of the workbench, in the order the agent is offered them. */
export const TOOL_NAMES = [
  "puzzle",
  "examples",
  "grammar",
  "components",
  "define",
  "instances",
  "execute",
  "synthesize",
  "render",
  "submit",
  "status",
] as const;

export type ToolName = (typeof TOOL_NAMES)[number];

/**
 * What open checks mean for a submission: `strict` refuses it, `override`
 * refuses it unless the agent asks to submit anyway, and `off` lets it pass.
 */
export const GATES = ["strict", "override", "off"] as const;

export type Gate = (typeof GATES)[number];

/** How the `synthesize` tool makes variations of the training pairs. */
export interface SynthesisSettings {
  /** One variation of a training pair per routine, numbered from 1. */
  readonly routines: readonly Routine[];
  readonly minimum: number;
}

export interface WorkbenchSettings {
  /** The operations the agent may call. */
  readonly tools: readonly ToolName[];
  readonly gate: Gate;
  readonly loop: boolean;
  readonly retries: number;
  readonly instances_first: boolean;
  readonly repeats: number | null;
  readonly synthesis: SynthesisSettings;
}
