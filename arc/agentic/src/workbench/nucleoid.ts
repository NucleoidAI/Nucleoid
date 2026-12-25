import { NucleoidError } from "../core/errors.ts";
import { InvalidDataError } from "../core/validation.ts";
import type { ObjectState, WorldModel } from "../domain/model.ts";
import type { Canvas, Label, World } from "../nucleoid/world.ts";
import type { Finding, Path } from "./findings.ts";
import { Rejection } from "./tool.ts";

export class NucleoidRejection extends Rejection {
  static {
    this.prototype.name = "NucleoidRejection";
  }
}

/** Runs a Nucleoid step and turns its failure into a refusal that says where. */
export async function diagnosed<Result>(
  path: Path,
  step: () => Promise<Result>,
): Promise<Result> {
  try {
    return await step();
  } catch (error) {
    if (error instanceof NucleoidError) {
      throw new NucleoidRejection(
        "nucleoid_error",
        [{ code: "nucleoid_error", path }],
        {
          diagnostic: error.report.diagnostic ?? error.message,
          program: error.report.program,
        },
      );
    }
    if (error instanceof InvalidDataError) {
      throw new NucleoidRejection(
        error.code,
        error.issues.map(({ code, path: at }) => ({
          code,
          path: [...path, ...at],
        })),
      );
    }
    throw error;
  }
}

/** An object the rules run over: its name and the statement that constructs it. */
interface Named {
  readonly instance_name: string;
  readonly implementation: string;
}

/**
 * Lets the rules of the world model run over the objects and returns each
 * object's resulting state. The rules give every object a state, and there is
 * no object but these.
 */
export async function apply(
  world: World,
  canvas: Canvas,
  { class_declaration, declarations }: WorldModel,
  instances: readonly Named[],
  path: Path,
): Promise<ObjectState[]> {
  const objects: ObjectState[] = await diagnosed(path, () =>
    world.execute(
      canvas,
      class_declaration,
      declarations,
      instances.map(({ implementation }) => implementation),
    ),
  );

  const issues: Finding[] = [
    ...objects
      .filter(({ id }) =>
        instances.every(({ instance_name }) => instance_name !== id),
      )
      .map(({ id }): Finding => ({
        code: "unknown_object",
        path: [...path, id],
      })),
    ...instances.flatMap(({ instance_name }, index: number): Finding[] =>
      objects.some(({ id }) => id === instance_name)
        ? []
        : [{ code: "no_object", path: [...path, "instances", index] }],
    ),
  ];
  if (issues.length > 0) {
    throw new NucleoidRejection("invalid_object_states", issues);
  }
  return objects;
}

export async function relabelled(
  world: World,
  canvas: Canvas,
  { class_declaration, declarations }: WorldModel,
  instances: readonly Named[],
  label?: Label,
): Promise<ObjectState[] | undefined> {
  try {
    return await world.relabel(
      canvas,
      class_declaration,
      declarations,
      instances.map(({ implementation }) => implementation),
      label,
    );
  } catch (error) {
    if (error instanceof NucleoidError || error instanceof InvalidDataError) {
      return undefined;
    }
    throw error;
  }
}
