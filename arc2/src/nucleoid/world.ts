import { conform, InvalidDataError } from "../core/validation.ts";
import type { ReadonlyGrid } from "../domain/matrix.ts";
import type { ObjectState } from "../domain/model.ts";
import { ObjectStateSchema, ObjectStatesSchema } from "../domain/schema.ts";
import type { NucleoidRuntime } from "./runtime.ts";

/** The size of the grid a program's objects live on. */
export interface Canvas {
  width: number;
  height: number;
}

export function canvasOf(matrix: ReadonlyGrid): Canvas {
  return { width: matrix[0].length, height: matrix.length };
}

/** An instance as far as the world needs it to hand over its output state. */
interface Attachable {
  instance_name: string;
  output_value?: ObjectState | undefined;
}

/**
 * The symbolic side of the world model: it composes Nucleoid programs from
 * the induced class, its declarative rules and the instances'
 * implementations, and reads back the object states they produce.
 */
export class World {
  constructor(private readonly runtime: NucleoidRuntime) {}

  /**
   * Constructs one object on its own, without the rules, and returns the
   * state its implementation gives it. Trailing statements follow the
   * implementation.
   */
  async instantiate(
    canvas: Canvas,
    class_declaration: string,
    implementation: string,
    ...statements: string[]
  ): Promise<ObjectState> {
    return conform(
      ObjectStateSchema,
      await this.runtime.run(
        program(canvas, class_declaration, implementation, ...statements),
      ),
      "invalid_object_state",
    );
  }

  /**
   * Constructs every object, lets the declarative rules run over them, and
   * returns each object's resulting state.
   */
  async execute(
    canvas: Canvas,
    class_declaration: string,
    declarations: readonly string[],
    implementations: readonly string[],
  ): Promise<ObjectState[]> {
    return conform(
      ObjectStatesSchema,
      await this.runtime.run(
        program(
          canvas,
          class_declaration,
          ...declarations,
          ...implementations,
          "Object[:]",
        ),
      ),
      "invalid_object_states",
    );
  }
}

/** Gives each object to the instance of its name, as that instance's output state. */
export function attach(
  objects: readonly ObjectState[],
  instances: readonly Attachable[],
): void {
  for (const object of objects) {
    const instance = instances.find(
      ({ instance_name }) => object.id === instance_name,
    );
    if (!instance) {
      throw new InvalidDataError("object_without_instance", [
        { code: "unknown_object", path: [object.id] },
      ]);
    }
    instance.output_value = object;
  }
}

function program(canvas: Canvas, ...statements: string[]): string {
  return [
    `canvas_width = ${canvas.width}`,
    `canvas_height = ${canvas.height}`,
    ...statements,
  ].join("\n\n");
}
