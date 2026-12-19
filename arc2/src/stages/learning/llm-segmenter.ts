import * as z from "zod";
import { conform } from "../../core/validation.ts";
import type {
  Attempt,
  InducedTrainingSet,
  SegmentedInstance,
} from "../../domain/model.ts";
import { GridSchema } from "../../domain/schema.ts";
import { layout, wholeDataset } from "../../llm/assistant.ts";
import {
  trainingSegmenters,
  type StageServices,
  type TrainingSegmenter,
} from "../contracts.ts";

const Response = z.looseObject({
  result: z.array(
    z.looseObject({
      input_instance_matrix: GridSchema,
      output_instance_matrix: GridSchema,
    }),
  ),
});

/** Asks the language model for the objects of each given training pair. */
@trainingSegmenters.register("llm")
export class LlmTrainingSegmenter implements TrainingSegmenter {
  constructor(private readonly services: StageServices) {}

  async segment({
    attempts,
    train,
  }: {
    attempts: readonly Attempt[];
    train: InducedTrainingSet;
  }): Promise<SegmentedInstance[]> {
    const { result } = conform(
      Response,
      await this.services.assistant.generate({
        few_shot: wholeDataset,
        grammar: true,
        messages: [
          {
            role: "user",
            content: layout([
              "rejected_attempts:",
              JSON.stringify(attempts),
              "query:",
              JSON.stringify({
                ...train,
                dataset: train.dataset.map((pair) => ({
                  ...pair,
                  instances: [
                    {
                      input_instance_matrix: "<INPUT_INSTANCE_MATRIX>",
                      output_instance_matrix: "<OUTPUT_INSTANCE_MATRIX>",
                    },
                  ],
                })),
              }),
              "json_format:",
              "{",
              '  "result": [{',
              '    "input_instance_matrix": <INPUT_INSTANCE_MATRIX>,',
              '    "output_instance_matrix": <OUTPUT_INSTANCE_MATRIX>',
              "  }]",
              "}",
            ]),
          },
        ],
      }),
      "invalid_training_segmentation",
    );

    return result;
  }
}
