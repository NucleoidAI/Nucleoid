import { requires } from "../../core/decorators/index.ts";
import { blank, measure, merge, type Grid } from "../../domain/matrix.ts";
import type {
  ObjectState,
  Routine,
  SynthesizedInstance,
  WorldModel,
} from "../../domain/model.ts";
import { drawn } from "../../domain/state.ts";
import { movable, vary } from "../../domain/synthesis.ts";
import { canvasOf, type World } from "../../nucleoid/world.ts";
import type { Observer } from "../events.ts";
import { misdescribed, unplaced, type Finding } from "../findings.ts";
import type { Loop } from "../loop.ts";
import { apply, diagnosed } from "../nucleoid.ts";
import {
  pathOfSynthesized,
  type PairSlot,
  type Progress,
  type SynthesisOutcome,
  type SynthesizedPair,
} from "../progress.ts";
import { SynthesizeInput } from "../schema.ts";
import { Rejection, tool, type Answer } from "../tool.ts";
import { defined, open, Toolset } from "../toolset.ts";

/**
 * The step between learning and predicting: the solver makes variations of
 * the training pairs, objects the puzzle does not show, and the agent applies
 * the world model to them as it will to the test input. A variation tests
 * whether the model holds beyond the pairs it was generalized from.
 *
 * The solver moves and turns the objects; the agent constructs each copy and
 * draws its output, and the rules decide what that output is. A copy whose
 * drawing agrees with its output state is kept.
 */
export class SynthesisTools extends Toolset {
  constructor(
    progress: Progress,
    loop: Loop | undefined,
    private readonly world: World,
    /** One variation of a training pair per routine, numbered from 1. */
    private readonly routines: readonly Routine[],
    private readonly observe: Observer,
  ) {
    super(progress, loop);
  }

  @tool({
    name: "synthesize",
    description:
      "Makes a variation of one training pair: a copy of each of its objects, moved and turned. Without `implementations`, returns the copies. With `implementations`, constructs each copy from its statement, runs the rules over the copies and returns each copy's output state.",
    input: SynthesizeInput,
  })
  @requires(open)
  @requires(defined)
  async synthesize({
    pair,
    variation,
    implementations,
  }: SynthesizeInput): Promise<Answer> {
    const { loop, progress } = this;
    const slot: PairSlot = progress.pair(pair);
    if (!loop && !slot.instances) {
      throw new Rejection("instances_undefined", [
        { code: "instances_undefined", path: ["train", pair] },
      ]);
    }
    const routine: Routine = this.routine(variation);
    loop?.requireTrained();
    loop?.requireVariation(pair, variation, implementations !== undefined);
    const synthesized: SynthesizedPair = this.copies(slot, variation, routine);

    if (implementations !== undefined) {
      try {
        return await this.execute(synthesized, implementations);
      } catch (error) {
        throw error instanceof Rejection
          ? this.failed(pair, variation, error)
          : error;
      }
    }

    const { canvas, instances } = synthesized;
    const input_matrix: Grid = merge(
      blank(canvas.height, canvas.width),
      ...instances.map(({ input_instance_matrix }) => input_instance_matrix),
    );
    return {
      result: {
        pair,
        variation,
        routine,
        input_matrix,
        copies: instances.map(
          ({ instance_name, source, input_instance_matrix }) => {
            const { matrix, x, y, width, height, volume } = measure(
              input_instance_matrix,
            );
            return {
              instance_name,
              source,
              x,
              y,
              width,
              height,
              volume,
              crop: matrix,
            };
          },
        ),
        remaining: this.work.remaining(),
      },
      display: {
        kind: "copies_synthesized",
        pair,
        variation,
        routine,
        source_matrix: slot.input_matrix,
        input_matrix,
        copies: instances.length,
      },
    };
  }

  private failed(
    pair: number,
    variation: number,
    rejection: Rejection,
  ): Rejection {
    return this.loop?.skip(pair, variation, rejection) ?? rejection;
  }

  private routine(variation: number): Routine {
    const routine: Routine | undefined = this.routines.at(variation - 1);
    if (!routine) {
      throw new Rejection("unknown_variation", [
        {
          code: "unknown_variation",
          path: ["variation"],
          expected: { minimum: 1, maximum: this.routines.length },
          actual: variation,
        },
      ]);
    }
    return routine;
  }

  /**
   * The variation of a training pair, made when it is first asked for: a copy
   * of each object, named after the object it is a copy of.
   */
  private copies(
    slot: PairSlot,
    variation: number,
    routine: Routine,
  ): SynthesizedPair {
    const { progress } = this;
    const { pair, instances = [] } = slot;
    const made: SynthesizedPair | undefined = progress.variation(
      pair,
      variation,
    );
    if (made) {
      return made;
    }

    if (instances.length === 0) {
      throw new Rejection("nothing_to_synthesize", [
        { code: "no_instances", path: ["train", pair, "instances"] },
      ]);
    }
    const blocked: Finding[] = instances.flatMap(
      ({ input_instance_matrix }, index: number): Finding[] =>
        movable(input_instance_matrix, routine)
          ? []
          : [
              {
                code: "out_of_range",
                path: ["train", pair, "instances", index],
              },
            ],
    );
    if (blocked.length > 0) {
      throw this.failed(
        pair,
        variation,
        new Rejection("invalid_variation", blocked, { routine }),
      );
    }

    const matrices: Grid[] = vary(
      slot.input_matrix,
      instances.map(({ input_instance_matrix }) => input_instance_matrix),
      routine,
    );
    const synthesized: SynthesizedPair = {
      pair,
      variation,
      routine,
      canvas: canvasOf(matrices[0]),
      instances: instances.map(
        ({ instance_name }, index: number): SynthesizedInstance => ({
          instance_name: `${instance_name}s${variation}`,
          source: instance_name,
          input_instance_matrix: matrices[index],
        }),
      ),
      executedAt: undefined,
    };
    progress.synthesize(synthesized);
    this.observe({ type: "copies", synthesized });
    return synthesized;
  }

  /**
   * Constructs every copy from the agent's statements and lets the rules run
   * over them. Each statement says itself which copy it constructs, by the
   * name it gives its object, and what it says of the copy's place, size and
   * color must be what the copy's cells measure.
   */
  private async execute(
    synthesized: SynthesizedPair,
    implementations: readonly string[],
  ): Promise<Answer> {
    const { loop, progress, world } = this;
    const model: WorldModel = progress.requireModel();
    const { pair, variation, canvas, instances } = synthesized;

    const states: ObjectState[] = [];
    for (const [index, implementation] of implementations.entries()) {
      const state = await diagnosed(["implementations", index], () =>
        world.instantiate(canvas, model.class_declaration, implementation),
      );
      states.push(state);
      this.observe({
        type: "instantiated",
        path: [...pathOfSynthesized(synthesized), "implementations", index],
        implementation,
        input_instance_matrix: instances.find(
          ({ instance_name }) => instance_name === state.id,
        )?.input_instance_matrix,
        input_value: state,
      });
    }

    const names: string[] = instances.map(({ instance_name }) => instance_name);
    const nameIssues: Finding[] = [
      ...states.flatMap(({ id }, index: number): Finding[] => {
        if (!names.includes(id)) {
          return [
            {
              code: "unknown_instance",
              path: ["implementations", index],
              expected: names,
              actual: id,
            },
          ];
        }
        return states.findIndex((state) => state.id === id) === index
          ? []
          : [
              {
                code: "duplicate_instance_name",
                path: ["implementations", index],
                actual: id,
              },
            ];
      }),
      ...names
        .filter((name: string) => states.every(({ id }) => id !== name))
        .map((name: string): Finding => ({
          code: "missing_instance",
          path: ["implementations"],
          expected: name,
        })),
    ];
    if (nameIssues.length > 0) {
      throw new Rejection("invalid_instances", nameIssues);
    }

    // Every copy has exactly one statement now: bring them into the copies' order.
    const constructed = instances.map((instance: SynthesizedInstance) => {
      const index: number = states.findIndex(
        ({ id }) => id === instance.instance_name,
      );
      return {
        index,
        instance_name: instance.instance_name,
        implementation: implementations[index],
        input_value: states[index],
        input_instance_matrix: instance.input_instance_matrix,
      };
    });

    const stateIssues: Finding[] = constructed.flatMap(
      ({ index, input_value, input_instance_matrix }) =>
        misdescribed(input_value, input_instance_matrix, [
          "implementations",
          index,
          "input_value",
        ]),
    );
    if (stateIssues.length > 0) {
      throw new Rejection("instance_mismatch", stateIssues);
    }

    const path = pathOfSynthesized(synthesized);
    const objects = await apply(world, canvas, model, constructed, path);
    this.observe({ type: "states", path, objects });

    const findings: Finding[] = [];
    for (const [index, instance] of instances.entries()) {
      const { implementation, input_value } = constructed[index];
      const output_value: ObjectState | undefined = objects.find(
        ({ id }) => id === instance.instance_name,
      );
      instance.implementation = implementation;
      instance.input_value = input_value;
      // The rules gave every copy a state, or the run was refused.
      if (output_value) {
        instance.output_value = output_value;
        if (loop) {
          const misplaced: Finding[] = unplaced([output_value], path);
          instance.misplaced = misplaced.length > 0;
          findings.push(...misplaced);
        }
      }
      // A drawing belongs to the output state it was drawn for. A copy that
      // is not drawn needs none: its place in the output stays empty.
      if (drawn(output_value)) {
        delete instance.output_instance_matrix;
      } else {
        instance.output_instance_matrix = blank(canvas.height, canvas.width);
      }
    }
    synthesized.executedAt = progress.revision;

    const outcome: SynthesisOutcome = progress.outcome(synthesized);
    const skipped: boolean = loop?.judge(synthesized) ?? false;
    return {
      result: {
        pair,
        variation,
        objects: instances.map(({ instance_name, output_value }) => ({
          instance_name,
          output_value,
          drawn: outcome.undrawn.includes(instance_name),
        })),
        ...(findings.length > 0 ? { checks: findings } : {}),
        ...(skipped ? { skipped } : {}),
        remaining: this.work.remaining(),
      },
      display: {
        kind: "copies_executed",
        pair,
        variation,
        instances,
        objects,
        findings,
        outcome,
        skipped,
      },
    };
  }
}
