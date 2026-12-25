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
import type { ObjectState, SynthesizedInstance } from "../../domain/model.ts";
import { cells } from "../../domain/state.ts";
import type { Canvas } from "../../nucleoid/world.ts";
import { placementLimit, type Finding, type Path } from "../findings.ts";
import type { Loop } from "../loop.ts";
import {
  pathOfSynthesized,
  type Progress,
  type SynthesizedPair,
} from "../progress.ts";
import { RenderInput, SubmitInput } from "../schema.ts";
import type { Gate } from "../settings.ts";
import { Rejection, tool, type Answer } from "../tool.ts";
import { defined, open, Toolset } from "../toolset.ts";

/** A synthesized copy with the variation it belongs to. */
interface Copy {
  readonly synthesized: SynthesizedPair;
  readonly instance: SynthesizedInstance;
}

/**
 * Places a drawing where its object's output state puts the object, on a
 * canvas that is at least as large as the given one. Only the drawing's shape
 * and colors count: the state says where it goes.
 */
function place(state: ObjectState, drawing: Grid, canvas: Canvas): Grid {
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
  return pad(
    crop(drawing),
    canvas.height,
    canvas.width,
    cells(state, "x"),
    cells(state, "y"),
  );
}

/**
 * The visual side of the work: the agent draws each object as its output
 * state describes it, and the workbench places the drawings and composes
 * those of the test objects into the prediction.
 */
export class CompositionTools extends Toolset {
  constructor(
    progress: Progress,
    loop: Loop | undefined,
    private readonly gate: Gate,
  ) {
    super(progress, loop);
  }

  @tool({
    name: "render",
    description:
      "Draws the output cells of one test object or of one synthesized copy. The drawing is cropped to its cells and placed where the object's output state puts it.",
    input: RenderInput,
  })
  @requires(open)
  @requires(defined)
  render({
    instance_name,
    output_instance_matrix,
    pair,
    variation,
  }: RenderInput): Promise<Answer> {
    const { progress } = this;
    const copies: Copy[] = progress.synthesized.flatMap(
      (synthesized: SynthesizedPair): Copy[] =>
        (pair === undefined || synthesized.pair === pair) &&
        (variation === undefined || synthesized.variation === variation)
          ? synthesized.instances
              .filter((instance) => instance.instance_name === instance_name)
              .map((instance) => ({ synthesized, instance }))
          : [],
    );

    // A call that names a pair or a variation means a copy, never a test object.
    const copyOnly: boolean = pair !== undefined || variation !== undefined;
    if (!copyOnly && copies.length === 0) {
      return Promise.resolve(
        this.renderTest(instance_name, output_instance_matrix),
      );
    }

    const places: (string | number)[][] = [
      ...(!copyOnly &&
      progress.test.instances?.some(
        (instance) => instance.instance_name === instance_name,
      )
        ? [["test"]]
        : []),
      ...copies.map(({ synthesized }) => [...pathOfSynthesized(synthesized)]),
    ];
    if (places.length > 1) {
      // The name alone does not say which object is drawn: nothing is.
      throw new Rejection("ambiguous_instance", [
        { code: "ambiguous_instance", path: ["instance_name"], actual: places },
      ]);
    }
    const [copy] = copies;
    if (!copy) {
      throw new Rejection("unknown_instance", [
        { code: "unknown_instance", path: ["instance_name"] },
      ]);
    }
    return Promise.resolve(this.renderCopy(copy, output_instance_matrix));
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
    const { loop, progress, gate } = this;
    const { output_canvas } = progress.requireModel();
    const { input_matrix, instances } = progress.test;

    const missing: Finding[] = this.work.missing();
    if (!instances || missing.length > 0) {
      throw (
        loop?.refusal("incomplete", missing) ??
        new Rejection("incomplete", missing, {
          remaining: this.work.remaining(),
        })
      );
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

  /** Draws a test object: its drawing becomes part of the prediction. */
  private renderTest(instance_name: string, drawing: Grid): Answer {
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
    instance.output_instance_matrix = place(state, drawing, {
      width: input_matrix[0].length,
      height: input_matrix.length,
    });
    const { x, y, width, height, volume } = measure(
      instance.output_instance_matrix,
    );
    const findings: Finding[] = progress
      .findingsOf(progress.test)
      .filter(({ path }) => path[1] === instance_name);

    return {
      result: {
        instance_name,
        placed: { x, y, width, height, volume },
        checks: findings,
        remaining: this.work.remaining(),
      },
      display: {
        kind: "output_rendered",
        instance_name,
        input_instance_matrix: instance.input_instance_matrix,
        output_value: state,
        output_instance_matrix: instance.output_instance_matrix,
        findings,
      },
    };
  }

  /**
   * Draws a synthesized copy. The copy is validated when the drawing has the
   * place, size and figure its output state asks for; a drawing that has not
   * leaves the copy out of its synthesized pair.
   */
  private renderCopy({ synthesized, instance }: Copy, drawing: Grid): Answer {
    const { loop, progress } = this;
    const { pair, variation, canvas } = synthesized;
    const { instance_name, output_value: state } = instance;
    const path: Path = pathOfSynthesized(synthesized);
    loop?.requireUnskipped(pair, variation);
    if (!state || !progress.applied(synthesized)) {
      throw new Rejection("not_executed", [{ code: "not_executed", path }]);
    }
    loop?.requireUndrawn(synthesized, instance_name);

    instance.output_instance_matrix = place(state, drawing, canvas);
    const { x, y, width, height, volume } = measure(
      instance.output_instance_matrix,
    );
    const findings: Finding[] = progress.mismatches(synthesized, instance);
    const skipped: boolean = loop?.judge(synthesized) ?? false;

    return {
      result: {
        instance_name,
        pair,
        variation,
        placed: { x, y, width, height, volume },
        validated: findings.length === 0,
        ...(skipped ? { skipped } : {}),
        checks: findings,
        remaining: this.work.remaining(),
      },
      display: {
        kind: "copy_rendered",
        pair,
        variation,
        instance_name,
        input_instance_matrix: instance.input_instance_matrix,
        output_value: state,
        output_instance_matrix: instance.output_instance_matrix,
        findings,
        outcome: progress.outcome(synthesized),
        skipped,
      },
    };
  }
}
