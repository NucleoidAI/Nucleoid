import * as z from "zod";
import type { Selection } from "../core/registry.ts";
import { FEW_SHOT_SCOPES } from "../data/library.ts";
import { GATES, TOOL_NAMES } from "../workbench/settings.ts";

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

/** Every setting of a run. Paths start from the project directory. */
export const ConfigSchema = z.strictObject({
  /** The puzzle a run without a puzzle ID solves. */
  puzzle_id: z.string().min(1).default("9af7a82c"),

  paths: z
    .strictObject({
      /** The ARC puzzles, one `<puzzle_id>.json` each. */
      puzzles: z.string().default("../data/training"),
      /** The instruction datasets the agent may read as examples. */
      datasets: z.string().default("../dataset"),
      /** The grammar of the Nucleoid code in the instruction datasets. */
      grammar: z.string().default("../arc.ebnf"),
      /** Where each run writes `<puzzle_id>.log.json`. */
      logs: z.string().default("logs"),
      /**
       * Environment files, read in order; a variable that is already set
       * keeps its value. `DOTENV_CONFIG_PATH` replaces the list.
       */
      env: z.array(z.string()).default(["../.env"]),
    })
    .prefault({}),

  few_shot: z
    .strictObject({
      /**
       * `all` offers every instruction dataset; `puzzle` offers the genesis
       * datasets and the running puzzle's own.
       */
      scope: z.enum(FEW_SHOT_SCOPES).default("all"),
      search: z
        .strictObject({
          model: z.string().min(1).default("typesafe/jev-1.16"),
          relevance: z.number().min(0).max(1).default(0.5),
          results: z.int().min(1).nullable().default(null),
        })
        .nullable()
        .prefault({}),
    })
    .prefault({}),

  reporter: selection("terminal"),
  nucleoid: selection("process"),
  /** Who manages the flow. */
  conductor: selection("opencode"),

  workbench: z
    .strictObject({
      /** The operations the agent may call. A run ends with `submit`. */
      tools: z
        .array(z.enum(TOOL_NAMES))
        .refine((tools) => tools.includes("submit"), {
          error: "The tools must include submit",
        })
        .refine((tools) => new Set(tools).size === tools.length, {
          error: "The tools must not repeat",
        })
        .default([...TOOL_NAMES]),
      /**
       * What open checks mean for a submission: `strict` refuses it,
       * `override` refuses it unless the agent asks to submit anyway, and
       * `off` lets it pass.
       */
      gate: z.enum(GATES).default("override"),
      loop: z.boolean().default(true),
      retries: z.int().min(0).default(3),
      instances_first: z.boolean().default(true),
      repeats: z.int().min(1).nullable().default(5),
      /** How the `synthesize` tool makes variations of the training pairs. */
      synthesis: z
        .strictObject({
          /**
           * One variation of a training pair per routine: every object of the
           * pair is moved by `x` columns and `y` rows, then turned clockwise
           * by `rotation` degrees.
           */
          routines: z
            .array(
              z.strictObject({
                x: z.int().default(0),
                y: z.int().default(0),
                rotation: z.int().multipleOf(90).default(0),
              }),
            )
            .min(1)
            .default([{ x: 1, y: 1, rotation: 90 }]),
          minimum: z.int().min(0).default(1),
        })
        .prefault({}),
    })
    .prefault({}),
});

export type Config = z.infer<typeof ConfigSchema>;
