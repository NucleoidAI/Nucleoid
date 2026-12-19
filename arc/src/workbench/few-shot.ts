import type { Example } from "../data/library.ts";
import { countChanges } from "../domain/change.ts";

/**
 * The examples as one JSON document, each of them whole: what the model has
 * in its context from the start when the agent does not ask for them one by
 * one. As in the list of the `examples` tool, the `changes` of an example
 * show whether it is related to a puzzle.
 */
export function fewShot(examples: readonly Example[]): string {
  return JSON.stringify({
    examples: examples.map(({ id, dataset }: Example) => ({
      id,
      changes: countChanges(dataset.dataset.flatMap((pair) => pair.instances)),
      example: dataset,
    })),
  });
}
