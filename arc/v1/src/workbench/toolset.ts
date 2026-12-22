import type { Progress } from "./progress.ts";
import { Rejection } from "./tool.ts";

/**
 * A group of tools that belong together. Each of its `@tool` methods is one
 * operation the agent may call; all tool sets of a run work on the same
 * progress.
 */
export abstract class Toolset {
  constructor(readonly progress: Progress) {}
}

/** Nothing changes once the prediction is frozen. */
export function open({ progress }: Toolset): void {
  if (progress.prediction) {
    throw new Rejection("prediction_frozen");
  }
}

/** Objects need the class that constructs them. */
export function defined({ progress }: Toolset): void {
  progress.requireModel();
}
