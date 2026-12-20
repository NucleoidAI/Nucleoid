import * as z from "zod";
import type { Selection } from "../core/registry.ts";
import { FEW_SHOT_DELIVERIES, FEW_SHOT_SCOPES } from "../data/library.ts";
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
      puzzles: z.string().default("data/training"),
      /** The instruction datasets the agent gets as examples. */
      datasets: z.string().default("src/dataset"),
      /** The grammar of the Nucleoid code in the instruction datasets. */
      grammar: z.string().default("arc.ebnf"),
      /** The PDF of every instruction dataset that `dataset:pdf` writes. */
      catalog: z.string().default("dataset.pdf"),
      /** Where each run writes `<puzzle_id>.log.json`. */
      logs: z.string().default("logs"),
      /**
       * Environment files, read in order; a variable that is already set
       * keeps its value. `DOTENV_CONFIG_PATH` replaces the list.
       */
      env: z.array(z.string()).default([".env"]),
    })
    .prefault({}),

  few_shot: z
    .strictObject({
      /**
       * `all` takes every instruction dataset as an example; `puzzle` takes
       * the genesis datasets and the running puzzle's own; `none` takes none,
       * for a model that was trained on them.
       */
      scope: z.enum(FEW_SHOT_SCOPES).default("all"),
      /**
       * `context` puts all these examples into the model's context from the
       * start; `tool` offers the `examples` tool instead, with which the agent
       * asks for the ones it wants.
       */
      delivery: z.enum(FEW_SHOT_DELIVERIES).default("context"),
    })
    .prefault({}),

  reporter: selection("terminal"),
  nucleoid: selection("process"),
  /** Who manages the flow. */
  conductor: selection("opencode"),

  workbench: z
    .strictObject({
      /**
       * The operations the agent may call. A run ends with `submit`. It
       * offers `examples` only with the few-shot delivery `tool`.
       */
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
      /**
       * How each input is separated into connected components before the
       * agent reads it: the `puzzle` tool hands them over with the grids.
       * `null` leaves the separating to the agent.
       */
      separation: z
        .strictObject({
          /** `4` joins cells that share a side; `8` also joins cells that share a corner. */
          connectivity: z.union([z.literal(4), z.literal(8)]).default(8),
          /** Whether joined cells must have the same color. */
          same_color: z.boolean().default(false),
          /** How many cells may lie between two cells that still join. */
          gap: z.int().min(0).max(30).default(0),
        })
        .nullable()
        .prefault({}),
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
        })
        .prefault({}),
    })
    .prefault({}),
});

export type Config = z.infer<typeof ConfigSchema>;
