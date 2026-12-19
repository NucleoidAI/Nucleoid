import * as z from "zod";
import type { JsonValue } from "../core/json.ts";
import type { ObjectState } from "./model.ts";
import { OUTPUT_CANVASES } from "./model.ts";

/**
 * Schemas of the data that crosses into the solver: model responses, Nucleoid
 * results, and puzzle and dataset files. They describe values as they are,
 * without defaults or transforms, so `conform` can hand back the value itself.
 */

const rectangular = (rows: readonly (readonly unknown[])[]): boolean =>
  rows.every((row) => row.length === (rows[0]?.length ?? 0));

/** A rectangular grid of ARC colors; `[]` is a grid without cells. */
export const GridSchema = z
  .array(z.array(z.int().min(0).max(9)))
  .refine(rectangular, { error: "not_rectangular" });

export const OutputCanvasSchema = z.enum(OUTPUT_CANVASES);

const JsonSchema: z.ZodType<JsonValue> = z.json();

/** An object Nucleoid reports: an `id` and any JSON properties. */
export const ObjectStateSchema: z.ZodType<ObjectState> = z
  .record(z.string(), JsonSchema)
  .and(z.object({ id: z.string() }));

export const ObjectStatesSchema = z.array(ObjectStateSchema);

const ArcPairSchema = z.object({
  input: GridSchema.min(1),
  output: GridSchema.min(1),
});

/** An ARC puzzle file: its training pairs and at least one test pair. */
export const PuzzleFileSchema = z.object({
  train: z.array(ArcPairSchema),
  test: z.array(ArcPairSchema).min(1),
});

/**
 * An instruction dataset file, as far as the few-shot views read it; every
 * other key passes through to the prompt untouched.
 */
export const InstructionDatasetSchema = z.looseObject({
  dataset: z.array(
    z.looseObject({
      instances: z.array(
        z.looseObject({
          input_instance_matrix: GridSchema,
          output_instance_matrix: GridSchema,
          input_value: z.looseObject({}),
        }),
      ),
    }),
  ),
});

export type InstructionDataset = z.infer<typeof InstructionDatasetSchema>;
