import * as z from "zod";
import * as runtime from "./lib/nucleoid.ts";
import { StateSchema, type Grid, type Rules, type State } from "./types.ts";

export { version } from "./lib/nucleoid.ts";

const failure = "Nucleoid execution failed: ";

export class NucleoidError extends Error {
  constructor(readonly diagnostic: string) {
    super(failure + diagnostic);
  }
}

export class StateError extends Error {
  constructor(
    readonly code: string,
    readonly expected?: unknown,
  ) {
    super(code);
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
  if (state.id !== name) throw new StateError("unexpected_instance_id", name);
  return state;
}

export async function execute(
  canvas: Grid,
  rules: Rules,
  encoded: readonly { instance_name: string; implementation: string }[],
): Promise<State[]> {
  const values = await run(
    canvas,
    rules.class_declaration,
    ...rules.declarations,
    ...encoded.map(({ implementation }) => implementation),
    "Object[:]",
  );
  const objects = z.array(StateSchema).parse(values);
  const names = new Set(objects.map((state) => state.id));
  if (names.size !== objects.length || names.size !== encoded.length) {
    throw new StateError("invalid_object_count", encoded.length);
  }
  for (const { instance_name } of encoded) {
    if (!names.has(instance_name)) {
      throw new StateError("missing_output_state", instance_name);
    }
  }
  return objects;
}
