import { conform } from "../core/validation.ts";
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

export interface Label {
  readonly instance_name: string;
  readonly kind: string;
}

/**
 * The symbolic side of the world model: it composes Nucleoid programs from
 * the class, its declarative rules and the instances' implementations, and
 * reads back the object states they produce.
 */
export class World {
  constructor(private readonly runtime: NucleoidRuntime) {}

  /**
   * Constructs one object on its own, without the rules, and returns the
   * state its implementation gives it.
   */
  async instantiate(
    canvas: Canvas,
    class_declaration: string,
    implementation: string,
  ): Promise<ObjectState> {
    return conform(
      ObjectStateSchema,
      await this.runtime.run(
        program(canvas, class_declaration, implementation),
      ),
      "invalid_object_state",
    );
  }

  /**
   * Constructs every object, lets the declarative rules run over them, and
   * returns each object's resulting state. Without implementations it checks
   * that the class and its rules run at all.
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

  async relabel(
    canvas: Canvas,
    class_declaration: string,
    declarations: readonly string[],
    implementations: readonly string[],
    label?: Label,
  ): Promise<ObjectState[]> {
    return conform(
      ObjectStatesSchema,
      await this.runtime.run(
        program(
          canvas,
          class_declaration,
          ...implementations,
          ...(label
            ? [`${label.instance_name}.kind = ${JSON.stringify(label.kind)}`]
            : []),
          ...declarations,
          "Object[:]",
        ),
      ),
      "invalid_object_states",
    );
  }
}

function program(canvas: Canvas, ...statements: string[]): string {
  return [
    `canvas_width = ${canvas.width}`,
    `canvas_height = ${canvas.height}`,
    ...statements,
  ].join("\n\n");
}
