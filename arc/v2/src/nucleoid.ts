import * as z from "zod";
import * as runtime from "../../ref/src/lib/nucleoid.ts";
import {
  StateSchema,
  type Encoded,
  type Grid,
  type Rules,
  type State,
} from "./types.ts";

export { version } from "../../ref/src/lib/nucleoid.ts";

const failure = "Nucleoid execution failed: ";

export class NucleoidError extends Error {
  constructor(readonly diagnostic: string) {
    super(failure + diagnostic);
  }
}

async function run(canvas: Grid, ...statements: string[]): Promise<unknown> {
  const source = [
    `canvas_width = ${canvas[0].length}`,
    `canvas_height = ${canvas.length}`,
    ...statements,
  ].join("\n\n");
  try {
    return await runtime.run(source);
  } catch (error) {
    if (
      error instanceof Error &&
      error.message.startsWith(failure) &&
      error.cause instanceof Error &&
      "code" in error.cause &&
      typeof error.cause.code === "number"
    ) {
      throw new NucleoidError(error.message.slice(failure.length));
    }
    throw error;
  }
}

export async function instantiate(
  canvas: Grid,
  rules: Rules,
  name: string,
  implementation: string,
  synthesized: boolean,
): Promise<State> {
  const value = await run(
    canvas,
    rules.class_declaration,
    implementation,
    ...(synthesized ? [name] : []),
  );
  const state = StateSchema.parse(value);
  if (state.id !== name) throw new Error("unexpected_instance_id");
  return state;
}

export async function execute(canvas: Grid, rules: Rules, encoded: Encoded[]) {
  const values = await run(
    canvas,
    rules.class_declaration,
    ...rules.declarations,
    ...encoded.map(({ implementation }) => implementation),
    "Object[:]",
  );
  const objects = z.array(StateSchema).parse(values);
  const byName = new Map(objects.map((state) => [state.id, state]));
  if (byName.size !== objects.length || byName.size !== encoded.length) {
    throw new Error("invalid_object_count");
  }
  const instances = encoded.map((instance) => {
    const output_value = byName.get(instance.instance_name);
    if (!output_value) throw new Error("missing_output_state");
    return { ...instance, output_value };
  });
  return { objects, instances };
}
