import * as z from "zod";
import { conform } from "../../core/validation.ts";
import { crop, type Measurement } from "../../domain/matrix.ts";
import {
  isLearned,
  type InducedTrainingSet,
  type Orientation,
} from "../../domain/model.ts";
import type { InstructionDataset } from "../../domain/schema.ts";
import { layout, type FewShotView } from "../../llm/assistant.ts";
import {
  implementers,
  type Encodable,
  type Implementer,
  type StageServices,
} from "../contracts.ts";

const Response = z.looseObject({
  implementation: z.string().min(1),
});

/** A dataset without its rules, each object's grids cropped to the object. */
const implementations: FewShotView = (dataset: InstructionDataset) => ({
  ...dataset,
  declarations: undefined,
  dataset: dataset.dataset.map(({ instances }) => ({
    instances: instances.map((instance) => ({
      ...instance,
      input_instance_matrix: crop(instance.input_instance_matrix),
      output_instance_matrix: crop(instance.output_instance_matrix),
    })),
  })),
});

/** Asks the language model for the statement that constructs an object. */
@implementers.register("llm")
export class LlmImplementer implements Implementer {
  constructor(private readonly services: StageServices) {}

  async implement({
    few_shot,
    train,
    instance,
    measurement: { x, y, width, height, volume },
    orientation,
  }: {
    few_shot: boolean;
    train: InducedTrainingSet;
    instance: Encodable;
    measurement: Measurement;
    orientation: Orientation;
  }): Promise<string> {
    const { implementation } = conform(
      Response,
      await this.services.assistant.generate({
        ...(few_shot ? { few_shot: implementations } : {}),
        grammar: true,
        messages: [
          {
            role: "assistant",
            content: layout([
              "current:",
              JSON.stringify({
                ...train,
                declarations: undefined,
                dataset: train.dataset
                  .filter(isLearned)
                  .map(({ instances }) => ({
                    instances: instances.map((learned) => ({
                      ...learned,
                      input_matrix: crop(learned.input_instance_matrix),
                      output_matrix: crop(learned.output_instance_matrix),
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
                    instances: [instance],
                    implementation: "<IMPLEMENTATION>",
                  },
                ],
              }),
              `input_x: ${x}`,
              `input_y: ${y}`,
              `input_width: ${width}`,
              `input_height: ${height}`,
              `orientation: ${orientation}`,
              `input_volume: ${volume}`,
              "json_format:",
              "{",
              '  "implementation": <IMPLEMENTATION>',
              // The two spaces after the brace are part of the prompt as it has
              // always been sent.
              "}  ",
            ]),
          },
        ],
      }),
      "invalid_implementation",
    );

    return implementation;
  }
}
