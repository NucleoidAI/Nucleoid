import { requires } from "../../core/decorators/index.ts";
import { frame } from "../../domain/canvas.ts";
import {
  blank,
  crop,
  measure,
  merge,
  pad,
  type Grid,
} from "../../domain/matrix.ts";
import type { ObjectState } from "../../domain/model.ts";
import { cells } from "../../domain/state.ts";
import type { Finding } from "../findings.ts";
import type { Progress } from "../progress.ts";
import { RenderInput, SubmitInput } from "../schema.ts";
import type { Gate } from "../settings.ts";
import { Rejection, tool, type Answer } from "../tool.ts";
import { defined, open, Toolset } from "../toolset.ts";

/**
 * The farthest column or row an output state may put an object at. ARC grids
 * have at most 30 cells a side; the limit only keeps a wild state from asking
 * for a canvas that cannot be held.
 */
const placementLimit = 1000;

/**
 * The visual side of the work: the agent draws each test object as its
 * output state describes it, and the workbench places the drawings and
 * composes them into the prediction.
 */
export class CompositionTools extends Toolset {
  constructor(
    progress: Progress,
    private readonly gate: Gate,
  ) {
    super(progress);
  }

  @tool({
    name: "render",
    description:
      "Draws the output cells of one test object. The drawing is cropped to its cells and placed where the object's output state puts it.",
    input: RenderInput,
  })
  @requires(open)
  @requires(defined)
  render({
    instance_name,
    output_instance_matrix,
  }: RenderInput): Promise<Answer> {
    const { progress } = this;
    const { input_matrix, instances } = progress.test;
    if (!instances || !progress.executed(progress.test)) {
      throw new Rejection("not_executed", [
        { code: "not_executed", path: ["test"] },
      ]);
    }
    const instance = instances.find(
      (candidate) => candidate.instance_name === instance_name,
    );
    if (!instance?.output_value) {
      throw new Rejection("unknown_instance", [
        { code: "unknown_instance", path: ["instance_name"] },
      ]);
    }

    const state: ObjectState = instance.output_value;
    for (const property of ["x", "y"]) {
      const offset: number = cells(state, property);
      if (offset < 0 || offset > placementLimit) {
        throw new Rejection("invalid_object_state", [
          {
            code: "out_of_range",
            path: [state.id, property],
            expected: { minimum: 0, maximum: placementLimit },
            actual: offset,
          },
        ]);
      }
    }

    // Only the drawing's shape and colors count: the state says where it goes.
    instance.output_instance_matrix = pad(
      crop(output_instance_matrix),
      input_matrix.length,
      input_matrix[0].length,
      cells(state, "x"),
      cells(state, "y"),
    );
    const { x, y, width, height, volume } = measure(
      instance.output_instance_matrix,
    );
    const findings: Finding[] = progress
      .findingsOf(progress.test)
      .filter(({ path }) => path[1] === instance_name);

    return Promise.resolve({
      result: {
        instance_name,
        placed: { x, y, width, height, volume },
        checks: findings,
        remaining: progress.remaining(),
      },
      display: {
        kind: "output_rendered",
        instance_name,
        input_instance_matrix: instance.input_instance_matrix,
        output_value: state,
        output_instance_matrix: instance.output_instance_matrix,
        findings,
      },
    });
  }

  @tool({
    name: "submit",
    description:
      "Composes the prediction from the test objects' drawings and freezes it. Nothing can change afterwards.",
    input: SubmitInput,
  })
  @requires(open)
  @requires(defined)
  submit({ override }: SubmitInput): Promise<Answer> {
    const { progress, gate } = this;
    const { output_canvas } = progress.requireModel();
    const { input_matrix, instances } = progress.test;

    const missing: Finding[] = progress.missing();
    if (!instances || missing.length > 0) {
      throw new Rejection("incomplete", missing, {
        remaining: progress.remaining(),
      });
    }

    const findings: Finding[] = progress.findings();
    if (
      findings.length > 0 &&
      (gate === "strict" || (gate === "override" && !override))
    ) {
      throw new Rejection("checks_open", findings, {
        override: gate === "override" ? "available" : "unavailable",
      });
    }

    // The canvas starts as large as the test input and grows with the
    // drawings; a later object covers what earlier ones put under it.
    const result_matrix: Grid = merge(
      blank(input_matrix.length, input_matrix[0].length),
      ...instances.flatMap(({ output_instance_matrix }) =>
        output_instance_matrix ? [output_instance_matrix] : [],
      ),
    );
    const overridden: boolean = findings.length > 0;
    progress.freeze({
      result_matrix: frame(result_matrix, output_canvas),
      overridden,
      findings,
    });

    return Promise.resolve({
      result: { frozen: true },
      display: { kind: "submitted", instances, overridden, findings },
    });
  }
}
