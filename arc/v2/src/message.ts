import { randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import * as z from "zod";
import { document } from "../../dataset/dataset.ts";
import {
  CodeSchema,
  GridSchema,
  RulesSchema,
  StateSchema,
  type Problem,
} from "./types.ts";

const LibrarySchema = z.array(
  RulesSchema.extend({
    dataset: z.array(
      z.strictObject({
        input_matrix: GridSchema,
        output_matrix: GridSchema,
        instances: z.array(
          z.looseObject({
            instance_name: z.string(),
            input_instance_matrix: GridSchema,
            output_instance_matrix: GridSchema,
            implementation: CodeSchema,
            input_value: StateSchema,
            output_value: StateSchema,
          }),
        ),
      }),
    ),
  }),
);

export function message(problem: Problem): string {
  const few_shot: unknown = JSON.parse(document());
  LibrarySchema.parse(few_shot);
  return JSON.stringify({
    control_id: randomUUID(),
    operation: "solve",
    grammar: readFileSync(new URL("../../arc.ebnf", import.meta.url), "utf8"),
    few_shot,
    train: problem.train.map(({ input, output }, index) => ({
      pair: index + 1,
      input_matrix: input,
      output_matrix: output,
    })),
    test: problem.test.map(({ input }, index) => ({
      test: index + 1,
      input_matrix: input,
    })),
  });
}
