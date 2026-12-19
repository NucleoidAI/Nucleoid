import * as z from "zod";
import { conform } from "../../core/validation.ts";
import {
  crop,
  pad,
  type Grid,
  type ReadonlyGrid,
} from "../../domain/matrix.ts";
import type { LearnedTrainingSet, ObjectState } from "../../domain/model.ts";
import { GridSchema } from "../../domain/schema.ts";
import { cells, outputState } from "../../domain/state.ts";
import { layout } from "../../llm/assistant.ts";
import {
  renderers,
  type Renderable,
  type Renderer,
  type StageServices,
} from "../contracts.ts";

const Response = z.looseObject({
  output_instance_matrix: GridSchema,
});

/**
 * Asks the language model to draw an object as its output state describes
 * it, then places the drawing where that state puts the object.
 */
@renderers.register("llm")
export class LlmRenderer implements Renderer {
  constructor(private readonly services: StageServices) {}

  async render({
    canvas,
    train,
    instance,
  }: {
    canvas: ReadonlyGrid;
    train: LearnedTrainingSet;
    instance: Renderable;
  }): Promise<Grid> {
    const state: ObjectState = outputState(instance);

    const { output_instance_matrix } = conform(
      Response,
      await this.services.assistant.generate({
        messages: [
          {
            role: "assistant",
            content: layout([
              "current:",
              JSON.stringify({
                ...train,
                dataset: train.dataset.map(({ instances }) => ({
                  instances: instances.map((learned) => ({
                    ...learned,
                    input_instance_matrix: crop(learned.input_instance_matrix),
                    output_instance_matrix: crop(
                      learned.output_instance_matrix,
                    ),
                    width: learned.input_value.width,
                    height: learned.input_value.height,
                    orientation: learned.input_value.orientation,
                    volume: learned.input_value.volume,
                  })),
                })),
              }),
            ]),
          },
          {
            role: "user",
            content: layout([
              "query:",
              JSON.stringify({
                dataset: [
                  {
                    instances: [
                      {
                        ...instance,
                        input_instance_matrix: crop(
                          instance.input_instance_matrix,
                        ),
                        width: instance.input_value.width,
                        height: instance.input_value.height,
                        orientation: instance.input_value.orientation,
                        volume: instance.input_value.volume,
                        output_instance_matrix: "<OUTPUT_INSTANCE_MATRIX>",
                      },
                    ],
                  },
                ],
              }),
              "json_format:",
              "{",
              '  "output_instance_matrix": <OUTPUT_INSTANCE_MATRIX>',
              "}",
            ]),
          },
        ],
      }),
      "invalid_rendering",
    );

    return pad(
      crop(output_instance_matrix),
      canvas.length,
      canvas[0].length,
      cells(state, "x"),
      cells(state, "y"),
    );
  }
}
