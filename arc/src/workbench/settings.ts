import type { Separation } from "../domain/matrix.ts";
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
}

export interface WorkbenchSettings {
  /** The operations the agent may call. */
  readonly tools: readonly ToolName[];
  readonly gate: Gate;
  /**
   * How the workbench separates each input into components before the agent
   * reads the puzzle; `null` leaves the separating to the agent.
   */
  readonly separation: Separation | null;
  readonly synthesis: SynthesisSettings;
}
