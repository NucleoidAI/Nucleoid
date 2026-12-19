import * as z from "zod";
import type { Selection } from "../core/registry.ts";
import { FEW_SHOT_SCOPES } from "../data/library.ts";

/**
 * Picks one registered implementation of a component: its name alone, or its
 * name with the options that implementation takes.
 */
const SelectionSchema = z
  .union([
    z.string().min(1),
    z.strictObject({
      use: z.string().min(1),
      options: z.record(z.string(), z.unknown()).default({}),
    }),
  ])
  .transform((value): Selection =>
    typeof value === "string" ? { use: value, options: {} } : value,
  );

/** A selection that falls back to the named implementation with its defaults. */
function selection(use: string): z.ZodDefault<typeof SelectionSchema> {
  return SelectionSchema.default({ use, options: {} });
}

const attempts = z.int().min(1).default(3);

/** Every setting of a run. Paths start from the project directory. */
export const ConfigSchema = z.strictObject({
  /** The puzzle a run without a puzzle ID solves. */
  puzzle_id: z.string().min(1).default("9af7a82c"),

  paths: z
    .strictObject({
      /** The ARC puzzles, one `<puzzle_id>.json` each. */
      puzzles: z.string().default("../arc/data/training"),
      /** The instruction datasets that prompts show as few-shot examples. */
      datasets: z.string().default("../arc/src/dataset"),
      /** The grammar of the Nucleoid code in the instruction datasets. */
      grammar: z.string().default("../arc/arc.ebnf"),
      /** Where each run writes `<puzzle_id>.log.json`. */
      logs: z.string().default("logs"),
      /** The PDF of the instruction datasets that `dataset:pdf` writes. */
      catalog: z.string().default("dataset.pdf"),
      /**
       * Environment files, read in order; a variable that is already set
       * keeps its value. `DOTENV_CONFIG_PATH` replaces the list.
       */
      env: z.array(z.string()).default([".env", "../arc/.env"]),
    })
    .prefault({}),

  few_shot: z
    .strictObject({
      /**
       * `all` shows every instruction dataset; `puzzle` shows the genesis
       * datasets and the running puzzle's own.
       */
      scope: z.enum(FEW_SHOT_SCOPES).default("all"),
    })
    .prefault({}),

  reporter: selection("terminal"),
  nucleoid: selection("process"),
  model: selection("openrouter"),

  learning: z
    .strictObject({
      /** How many segmentations all training pairs may take together. */
      attempts,
      inducer: selection("llm"),
      segmenter: selection("llm"),
    })
    .prefault({}),

  encoding: z
    .strictObject({
      orienter: selection("llm"),
      implementer: selection("llm"),
    })
    .prefault({}),

  augmentation: z
    .strictObject({
      synthesizer: selection("transform"),
    })
    .prefault({}),

  prediction: z
    .strictObject({
      /** How many segmentations the test input may take. */
      attempts,
      separator: selection("connected_components"),
      segmenter: selection("llm"),
      renderer: selection("llm"),
    })
    .prefault({}),

  batch: z
    .strictObject({
      /** The puzzles a batch without puzzle IDs solves. */
      puzzles: z
        .array(z.string().min(1))
        .default([
          "3aa6fb7a",
          "0ca9ddb6",
          "e9afcf9a",
          "6fa7a44f",
          "d631b094",
          "d037b0a7",
        ]),
      /** How many puzzles a batch solves at once. */
      concurrency: z.int().min(1).default(6),
    })
    .prefault({}),
});

export type Config = z.infer<typeof ConfigSchema>;
