import * as z from "zod";
import { conform } from "../../core/validation.ts";
import { crop, silhouette } from "../../domain/matrix.ts";
import type { InducedTrainingSet, Orientation } from "../../domain/model.ts";
import type { InstructionDataset } from "../../domain/schema.ts";
import { layout, type FewShotView } from "../../llm/assistant.ts";
import {
  orienters,
  type Encodable,
  type Orienter,
  type StageServices,
} from "../contracts.ts";

const Response = z.looseObject({
  orientation: z.union([z.number(), z.string()]),
});

/** Every object of a dataset as its silhouette and its orientation. */
const orientations: FewShotView = (dataset: InstructionDataset) =>
  dataset.dataset
    .flatMap(({ instances }) => instances)
    .map(({ input_instance_matrix, input_value }) => ({
      matrix: silhouette(crop(input_instance_matrix)),
      orientation: input_value.orientation,
    }));

/** Asks the language model which way an object's silhouette points. */
@orienters.register("llm")
export class LlmOrienter implements Orienter {
  constructor(private readonly services: StageServices) {}

  async orient({
    train,
    instance,
  }: {
    train: InducedTrainingSet;
    instance: Encodable;
  }): Promise<Orientation> {
    const { orientation } = conform(
      Response,
      await this.services.assistant.generate({
        few_shot: orientations,
        messages: [
          {
            role: "assistant",
            content: layout([
              "current:",
              JSON.stringify(
                train.dataset
                  .flatMap(({ instances }) => instances ?? [])
                  .map(({ input_instance_matrix, input_value }) => ({
                    matrix: silhouette(crop(input_instance_matrix)),
                    orientation: input_value.orientation,
                  })),
              ),
            ]),
          },
          {
            role: "user",
            content: layout([
              "query:",
              JSON.stringify({
                matrix: silhouette(crop(instance.input_instance_matrix)),
                orientation: "<ORIENTATION>",
              }),
              "json_format:",
              "{",
              '  "orientation": <ORIENTATION>,',
              "}",
            ]),
          },
        ],
      }),
      "invalid_orientation",
    );

    return orientation;
  }
}
