import * as z from "zod";
import { conform } from "../../core/validation.ts";
import type { TrainingSet, WorldModel } from "../../domain/model.ts";
import { OutputCanvasSchema } from "../../domain/schema.ts";
import { layout, wholeDataset } from "../../llm/assistant.ts";
import { inducers, type Inducer, type StageServices } from "../contracts.ts";

const Response = z.looseObject({
  result: z.looseObject({
    class_declaration: z.string(),
    declarations: z.array(z.string()),
    output_canvas: OutputCanvasSchema,
  }),
});

/** Asks the language model for the world model of the training pairs. */
@inducers.register("llm")
export class LlmInducer implements Inducer {
  constructor(private readonly services: StageServices) {}

  async induce(train: TrainingSet): Promise<WorldModel> {
    const {
      result: { class_declaration, declarations, output_canvas },
    } = conform(
      Response,
      await this.services.assistant.generate({
        few_shot: wholeDataset,
        grammar: true,
        messages: [
          {
            role: "user",
            content: layout([
              "query:",
              JSON.stringify({
                ...train,
                class_declaration: "<CLASS_DECLARATION>",
                declarations: "<DECLARATIONS>",
                output_canvas: "<OUTPUT_CANVAS>",
              }),
              "json_format:",
              "{",
              '  "result": {',
              '    "class_declaration": <CLASS_DECLARATION>,',
              '    "declarations": <DECLARATIONS>,',
              '    "output_canvas": <OUTPUT_CANVAS>',
              "  }",
              "}",
            ]),
          },
        ],
      }),
      "invalid_induction",
    );

    return { class_declaration, declarations, output_canvas };
  }
}
