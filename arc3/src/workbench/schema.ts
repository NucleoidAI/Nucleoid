import * as z from "zod";
import { GridSchema, OutputCanvasSchema } from "../domain/schema.ts";

/**
 * The arguments of each tool. Every schema is one flat object, because that
 * is the only argument shape every model provider accepts; what depends on
 * another field, such as `pair` on `scope`, the operation checks itself.
 * The descriptions reach the agent with the tool list.
 */

const Scope = z
  .enum(["train", "test"])
  .describe("`train` for a training pair, `test` for the test input.");

const Pair = z
  .int()
  .min(1)
  .describe("The number of a training pair, counted from 1.");

const none = z.strictObject({});

export const PuzzleInput = none;

export const ExamplesInput = z.strictObject({
  id: z
    .string()
    .min(1)
    .optional()
    .describe("The example to return. Without it, the examples are listed."),
  view: z
    .enum(["model", "full"])
    .default("full")
    .describe(
      "`model` returns the example's class, rules and output canvas only; `full` adds its annotated pairs.",
    ),
});

export const GrammarInput = none;

export const ComponentsInput = z.strictObject({
  scope: Scope,
  pair: Pair.optional(),
  side: z
    .enum(["input", "output"])
    .default("input")
    .describe("Which grid of a training pair. The test has only its input."),
  connectivity: z
    .union([z.literal(4), z.literal(8)])
    .default(8)
    .describe(
      "`4` joins cells that share a side; `8` also joins cells that share a corner.",
    ),
  same_color: z
    .boolean()
    .default(false)
    .describe("Whether joined cells must have the same color."),
  gap: z
    .int()
    .min(0)
    .max(30)
    .default(0)
    .describe("How many cells may lie between two cells that still join."),
});

export const DefineInput = z.strictObject({
  class_declaration: z
    .string()
    .min(1)
    .describe("The Nucleoid declaration of the class `Object`."),
  declarations: z
    .array(z.string().min(1))
    .describe(
      "The declarative rules over `$Object`, in order: one statement or one block each.",
    ),
  output_canvas: OutputCanvasSchema.describe(
    "How the composed output is framed. The canvas starts as large as the input and grows where an object reaches past it: `EXACT` keeps it as it is, `FIT` crops it to what is drawn.",
  ),
});

export const InstancesInput = z.strictObject({
  scope: Scope,
  pair: Pair.optional(),
  instances: z
    .array(
      z.strictObject({
        input_instance_matrix: GridSchema.describe(
          "The object's cells in the input: a matrix of the input's size, `0` everywhere else.",
        ),
        output_instance_matrix: GridSchema.optional().describe(
          "A training object's cells in the output: a matrix of the output's size, `0` everywhere else, and all `0` when the object leaves the output. A test object has none.",
        ),
        implementation: z
          .string()
          .min(1)
          .describe(
            "One Nucleoid statement that constructs the object under a name of its own: `<name> is Object(...)`.",
          ),
      }),
    )
    .describe("Every object of the grid."),
});

export const ExecuteInput = z.strictObject({
  scope: Scope,
  pair: Pair.optional().describe(
    "The number of a training pair, counted from 1. Without it, every training pair is executed.",
  ),
});

const Variation = z
  .int()
  .min(1)
  .describe("The number of a variation, counted from 1.");

export const SynthesizeInput = z.strictObject({
  pair: Pair.describe(
    "The number of the training pair the variation is made from, counted from 1.",
  ),
  variation: Variation.default(1),
  implementations: z
    .array(z.string().min(1))
    .optional()
    .describe(
      "One Nucleoid statement for each copy, in any order, that constructs the copy under its `instance_name`: `<instance_name> is Object(...)`. Without it, the copies are returned.",
    ),
});

export const RenderInput = z.strictObject({
  instance_name: z
    .string()
    .min(1)
    .describe("The name of a test object or of a synthesized copy."),
  output_instance_matrix: GridSchema.describe(
    "The object's output cells. Only their shape and colors count: the drawing is cropped and placed at the `x` and `y` of the object's output state.",
  ),
  pair: Pair.optional().describe(
    "For a synthesized copy, the number of the training pair it is made from. Needed only when several objects have the name.",
  ),
  variation: Variation.optional().describe(
    "For a synthesized copy, the number of its variation. Needed only when several objects have the name.",
  ),
});

export const SubmitInput = z.strictObject({
  override: z
    .boolean()
    .default(false)
    .describe("Submits although checks are open, where the run allows it."),
});

export const StatusInput = none;

export type ExamplesInput = z.infer<typeof ExamplesInput>;
export type ComponentsInput = z.infer<typeof ComponentsInput>;
export type DefineInput = z.infer<typeof DefineInput>;
export type InstancesInput = z.infer<typeof InstancesInput>;
export type ExecuteInput = z.infer<typeof ExecuteInput>;
export type SynthesizeInput = z.infer<typeof SynthesizeInput>;
export type RenderInput = z.infer<typeof RenderInput>;
export type SubmitInput = z.infer<typeof SubmitInput>;
