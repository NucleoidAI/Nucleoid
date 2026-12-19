import { randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import { memoize } from "../core/decorators/index.ts";
import type { InstructionLibrary } from "../data/library.ts";
import type { InstructionDataset } from "../domain/schema.ts";
import type { LanguageModel, Message } from "./model.ts";

/** What one prompt shows of each instruction dataset. */
export type FewShotView = (dataset: InstructionDataset) => unknown;

/** Shows each instruction dataset whole. */
export const wholeDataset: FewShotView = (dataset: InstructionDataset) =>
  dataset;

export interface Prompt {
  /** Adds the instruction datasets, each as this view shows it. */
  few_shot?: FewShotView;
  /** Adds the grammar of the Nucleoid code the datasets use. */
  grammar?: boolean;
  messages: readonly Message[];
}

/**
 * Lays a message out as labeled lines under a common margin, which is how
 * every prompt of the solver is written. A line may hold line breaks of its
 * own; they are not indented.
 */
export function layout(lines: readonly string[], margin = 10): string {
  const indent: string = " ".repeat(margin);
  const body: string = lines.map((line: string) => indent + line).join("\n");
  return `\n${body}\n${" ".repeat(margin - 2)}`;
}

function system(content: string): Message {
  return { role: "system", content };
}

/**
 * Asks the language model one question: the caller's messages, preceded by the
 * shared context every question may carry. A fresh control ID opens each
 * conversation so that no provider answers it from a cache.
 */
export class Assistant {
  constructor(
    private readonly model: LanguageModel,
    private readonly library: InstructionLibrary,
    private readonly grammarFile: string,
  ) {}

  async generate({
    few_shot,
    grammar = false,
    messages,
  }: Prompt): Promise<unknown> {
    return this.model.complete([
      system(layout([`control_id: ${randomUUID()}`], 6)),
      ...(grammar ? [system(await this.grammar())] : []),
      ...(few_shot ? [system(await this.fewShot(few_shot))] : []),
      ...messages,
    ]);
  }

  /** The few-shot message of a view, built once: the datasets do not change in a run. */
  @memoize
  private async fewShot(view: FewShotView): Promise<string> {
    const examples: string[] = (await this.library.datasets()).map(
      (dataset: InstructionDataset) => `${JSON.stringify(view(dataset))}\n`,
    );
    return layout(["few_shot:", examples.join(",")], 8);
  }

  @memoize
  private async grammar(): Promise<string> {
    return layout(["Grammar:", await readFile(this.grammarFile, "utf8")], 8);
  }
}
