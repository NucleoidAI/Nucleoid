import * as z from "zod";

export const GridSchema = z
  .array(z.array(z.int().min(0).max(9)).min(1))
  .refine((rows) => rows.every((row) => row.length === rows[0].length), {
    error: "not_rectangular",
  });

const input = GridSchema.min(1);

export const ProblemSchema = z.strictObject({
  train: z.array(z.strictObject({ input, output: input })).min(1),
  test: z.array(z.strictObject({ input })).min(1),
});

export const PuzzleSchema = ProblemSchema.extend({
  test: z.array(z.object({ input })).min(1),
});

export const SolutionSchema = z.strictObject({
  test: z.array(z.strictObject({ output: GridSchema })).min(1),
});

export const StateSchema = z.record(z.string(), z.unknown()).and(
  z.object({
    id: z.string().min(1),
    x: z.int(),
    y: z.int(),
    width: z.int().nonnegative(),
    height: z.int().nonnegative(),
    volume: z.int().nonnegative(),
    orientation: z.number().optional(),
  }),
);

export const CodeSchema = z.string().regex(/\S/);
export const RulesSchema = z.strictObject({
  class_declaration: CodeSchema,
  declarations: z.array(CodeSchema),
  output_canvas: z.enum(["EXACT", "FIT"]),
});

export type Grid = z.infer<typeof GridSchema>;
export type Problem = z.infer<typeof ProblemSchema>;
export type Solution = z.infer<typeof SolutionSchema>;
export type State = z.infer<typeof StateSchema>;
export type Rules = z.infer<typeof RulesSchema>;

export interface Mask {
  input_instance_matrix: Grid;
  output_instance_matrix?: Grid;
}

export interface Draft extends Mask {
  instance_name: string;
}

export interface Encoded extends Draft {
  implementation: string;
  input_value: State;
}

export interface Instance extends Encoded {
  output_value: State;
}

export interface Pair {
  input_matrix: Grid;
  output_matrix: Grid;
  instances?: Draft[];
}

export interface Measurement {
  x: number;
  y: number;
  width: number;
  height: number;
  volume: number;
}

export function messageOf(error: unknown): string {
  return typeof error === "object" && error !== null && "message" in error
    ? String(error.message)
    : String(error);
}
