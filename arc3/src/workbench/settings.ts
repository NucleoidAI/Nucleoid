/** The operations of the workbench, in the order the agent is offered them. */
export const TOOL_NAMES = [
  "puzzle",
  "examples",
  "grammar",
  "components",
  "define",
  "instances",
  "execute",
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

export interface WorkbenchSettings {
  /** The operations the agent may call. */
  readonly tools: readonly ToolName[];
  readonly gate: Gate;
}
