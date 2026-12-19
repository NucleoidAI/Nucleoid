import * as z from "zod";
import { conform } from "../../core/validation.ts";
import { crop, silhouette, type Grid } from "../../domain/matrix.ts";
import type { Attempt, LearnedTrainingSet } from "../../domain/model.ts";
import { GridSchema } from "../../domain/schema.ts";
import { layout } from "../../llm/assistant.ts";
import {
  testSegmenters,
  type SegmentedTestInstance,
  type StageServices,
  type TestSegmenter,
} from "../contracts.ts";

const Response = z.looseObject({
  result: z.looseObject({
    instances: z.array(z.looseObject({ instance_matrix: GridSchema })),
  }),
});

/** Every learned pair, and every object of it in each of its forms. */
function learned(train: LearnedTrainingSet): string {
  return JSON.stringify({
    class_declaration: train.class_declaration,
    dataset: train.dataset.map(({ input_matrix, instances }) => ({
      input_matrix,
      input_silhouette_matrix: silhouette(input_matrix),
      instances: instances.map((instance) => ({
        instance_matrix: instance.input_instance_matrix,
        instance_crop_matrix: crop(instance.input_instance_matrix),
        instance_silhouette_matrix: silhouette(instance.input_instance_matrix),
        instance_silhouette_crop_matrix: silhouette(
          crop(instance.input_instance_matrix),
        ),
        implementation: instance.implementation,
        x: instance.input_value.x,
        y: instance.input_value.y,
        width: instance.input_value.width,
        height: instance.input_value.height,
        orientation: instance.input_value.orientation,
        volume: instance.input_value.volume,
        value: instance.input_value,
      })),
    })),
  });
}

/** Asks the language model for the objects in each group of the test input. */
@testSegmenters.register("llm")
export class LlmTestSegmenter implements TestSegmenter {
  constructor(private readonly services: StageServices) {}

  async segment({
    attempts,
    train,
    partial_matrices,
  }: {
    attempts: readonly Attempt[];
    train: LearnedTrainingSet;
    partial_matrices: readonly Grid[];
  }): Promise<SegmentedTestInstance[]> {
    const current: string = layout(["current:", learned(train)]);
    const segmented: SegmentedTestInstance[] = [];

    for (const partial_matrix of partial_matrices) {
      const {
        result: { instances },
      } = conform(
        Response,
        await this.services.assistant.generate({
          grammar: true,
          messages: [
            { role: "assistant", content: current },
            {
              role: "user",
              content: layout([
                "rejected_attempts:",
                JSON.stringify(attempts),
                "query:",
                JSON.stringify({
                  class_declaration: train.class_declaration,
                  dataset: [
                    {
                      input_matrix: partial_matrix,
                      input_silhouette_matrix: silhouette(partial_matrix),
                      instances: [
                        {
                          instance_crop_matrix: "<INPUT_INSTANCE_CROP_MATRIX>",
                          instance_matrix: "<INSTANCE_MATRIX>",
                        },
                      ],
                    },
                  ],
                }),
                "json_format:",
                "{",
                '  "result": {',
                '    "instances": [{',
                '      "instance_crop_matrix": "<INPUT_INSTANCE_CROP_MATRIX>",',
                '      "instance_matrix": "<INSTANCE_MATRIX>"',
                "    }]",
                "  }",
                "}",
              ]),
            },
          ],
        }),
        "invalid_test_segmentation",
      );

      segmented.push(
        ...instances.map((instance) => ({
          ...instance,
          input_instance_matrix: instance.instance_matrix,
          instance_matrix: undefined,
        })),
      );
    }

    return segmented;
  }
}
