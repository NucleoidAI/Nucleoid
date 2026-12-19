import * as z from "zod";
import {
  moveInstance,
  pad,
  rotateInstance,
  type Grid,
} from "../../domain/matrix.ts";
import type {
  LearnedPair,
  LearnedTrainingSet,
  ObjectState,
  SynthesizedInstance,
} from "../../domain/model.ts";
import { attach, type Canvas } from "../../nucleoid/world.ts";
import {
  synthesizers,
  type SynthesisServices,
  type Synthesizer,
} from "../contracts.ts";

const Options = z.strictObject({
  /**
   * One variation of every training pair per routine: each object of the pair
   * is moved by `x` columns and `y` rows, then turned clockwise by `rotation`
   * degrees.
   */
  routines: z
    .array(
      z.strictObject({
        x: z.int().default(0),
        y: z.int().default(0),
        rotation: z.int().multipleOf(90).default(0),
      }),
    )
    .default([{ x: 1, y: 1, rotation: 90 }]),
});

type Options = z.infer<typeof Options>;

/**
 * Synthesizes training pairs by moving and turning the objects of the learned
 * ones. All copies of a pair share one canvas, the pair's input grown to hold
 * every copy, on which each is encoded anew and the rules then run.
 */
@synthesizers.register("transform", Options)
export class TransformSynthesizer implements Synthesizer {
  constructor(
    private readonly services: SynthesisServices,
    private readonly options: Options,
  ) {}

  get variations(): number {
    return this.options.routines.length;
  }

  async synthesize({
    train,
    pair,
    variation,
  }: {
    train: LearnedTrainingSet;
    pair: LearnedPair;
    variation: number;
  }): Promise<SynthesizedInstance[]> {
    const { encoder, world } = this.services;
    const { x, y, rotation } = this.options.routines[variation];

    const copies = pair.instances.map((instance) => ({
      instance,
      matrix: rotateInstance(
        moveInstance(instance.input_instance_matrix, x, y),
        rotation,
      ),
    }));

    const matrices: Grid[] = [
      pair.input_matrix,
      ...copies.map(({ matrix }) => matrix),
    ];
    const canvas: Canvas = {
      width: Math.max(...matrices.map((matrix) => matrix[0]?.length ?? 0)),
      height: Math.max(...matrices.map((matrix) => matrix.length)),
    };
    const synthesized: SynthesizedInstance[] = [];

    for (const { instance, matrix } of copies) {
      const input_instance_matrix: Grid = pad(
        matrix,
        canvas.height,
        canvas.width,
        0,
        0,
      );
      const instance_name = `${instance.instance_name}s${variation}`;

      const implementation: string = await encoder.encode({
        train,
        instance: { instance_name, input_instance_matrix },
        few_shot: true,
      });

      const input_value: ObjectState = await world.instantiate(
        canvas,
        train.class_declaration,
        implementation,
        instance_name,
      );

      // The keys a later step sets are already here, so they keep this order.
      synthesized.push({
        instance_name,
        input_value,
        output_value: undefined,
        implementation,
        input_instance_matrix,
        output_instance_matrix: undefined,
      });
    }

    attach(
      await world.execute(
        canvas,
        train.class_declaration,
        train.declarations,
        synthesized.map(({ implementation }) => implementation),
      ),
      synthesized,
    );

    return synthesized;
  }
}
