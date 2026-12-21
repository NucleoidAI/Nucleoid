import * as z from "zod";
import type { JsonValue } from "../core/json.ts";
import type { ObjectState } from "./model.ts";
import { OUTPUT_CANVASES } from "./model.ts";

/**
 * Schemas of the data that crosses into the solver: tool arguments, Nucleoid
 * results, and puzzle and dataset files.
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
 * An instruction dataset file, as far as the examples tool reads it; every
 * other key passes through to the agent untouched.
 */
export const InstructionDatasetSchema = z.looseObject({
  class_declaration: z.string(),
  declarations: z.array(z.string()),
  output_canvas: OutputCanvasSchema,
  dataset: z.array(
    z.looseObject({
      input_matrix: GridSchema,
      output_matrix: GridSchema,
      instances: z.array(
        z.looseObject({
          input_instance_matrix: GridSchema,
          output_instance_matrix: GridSchema,
        }),
      ),
    }),
  ),
});

export type InstructionDataset = z.infer<typeof InstructionDatasetSchema>;
