import { randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import * as z from "zod";
import { document } from "../../dataset/dataset.ts";
import * as Matrix from "../../ref/src/lib/Matrix.ts";
import { CodeSchema, GridSchema, RulesSchema, StateSchema } from "./types.ts";
import type {
  Draft,
  Grid,
  Instance,
  Pair,
  Rules,
  State,
  Train,
} from "./types.ts";

export type Operation =
  | "induce"
  | "segment_train"
  | "orientation"
  | "implementation"
  | "segment_test"
  | "render";

const exampleInstance = z.looseObject({
  instance_name: z.string(),
  input_instance_matrix: GridSchema,
  output_instance_matrix: GridSchema,
  implementation: CodeSchema,
  input_value: StateSchema,
  output_value: StateSchema,
});
const examplePair = z.strictObject({
  input_matrix: GridSchema,
  output_matrix: GridSchema,
  instances: z.array(exampleInstance),
});
const examples = z.array(RulesSchema.extend({ dataset: z.array(examplePair) }));

export class QueryError extends Error {
  constructor(readonly details: object) {
    super(JSON.stringify(details));
  }
}

function parse<T>(
  operation: Operation | "few_shot",
  text: string,
  schema: z.ZodType<T>,
): T {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    throw new QueryError({ operation, code: "invalid_json", path: [] });
  }
  const parsed = schema.safeParse(value);
  if (parsed.success) return parsed.data;
  const issues = parsed.error.issues.map((issue) => ({
    code: issue.code === "custom" ? issue.message : issue.code,
    path: issue.path,
    expected: "expected" in issue ? issue.expected : undefined,
  }));
  throw new QueryError({ operation, code: "invalid_shape", issues });
}

function mask(canvas: Grid) {
  return z
    .array(GridSchema.element.length(canvas[0].length))
    .length(canvas.length);
}

function matrices({ input_matrix, output_matrix }: Pair) {
  return { input_matrix, output_matrix };
}

function orientations({ dataset }: Train) {
  return dataset
    .flatMap(({ instances }) => instances ?? [])
    .filter(({ input_value }) => input_value)
    .map(({ input_instance_matrix, input_value }) => ({
      matrix: Matrix.silhouette(Matrix.crop(input_instance_matrix)),
      orientation: input_value.orientation,
    }));
}

function implementations(train: Train, context: "current" | "few_shot") {
  return {
    class_declaration: train.class_declaration,
    output_canvas: train.output_canvas,
    dataset: train.dataset.flatMap(({ instances }) => {
      if (!instances) return [];
      return {
        instances: instances
          .filter(({ implementation }) => implementation)
          .map((instance) => {
            const input = Matrix.crop(instance.input_instance_matrix);
            const output = Matrix.crop(instance.output_instance_matrix);
            return context === "current"
              ? { ...instance, input_matrix: input, output_matrix: output }
              : {
                  ...instance,
                  input_instance_matrix: input,
                  output_instance_matrix: output,
                };
          }),
      };
    }),
  };
}

function dimensions({ width, height, orientation, volume }: State) {
  return { width, height, orientation, volume };
}

function groupInput(input_matrix: Grid) {
  return {
    input_matrix,
    input_silhouette_matrix: Matrix.silhouette(input_matrix),
  };
}

function groupInstance(instance: Instance) {
  const { input_instance_matrix: matrix, input_value: value } = instance;
  const crop = Matrix.crop(matrix);
  return {
    instance_matrix: matrix,
    instance_crop_matrix: crop,
    instance_silhouette_matrix: Matrix.silhouette(matrix),
    instance_silhouette_crop_matrix: Matrix.silhouette(crop),
    implementation: instance.implementation,
    x: value.x,
    y: value.y,
    ...dimensions(value),
    value,
  };
}

function drawing(
  instance: Instance,
  output_instance_matrix: Grid | "<OUTPUT_INSTANCE_MATRIX>",
) {
  return {
    instance_name: instance.instance_name,
    input_instance_matrix: Matrix.crop(instance.input_instance_matrix),
    implementation: instance.implementation,
    input_value: instance.input_value,
    output_value: instance.output_value,
    ...dimensions(instance.input_value),
    output_instance_matrix,
  };
}

export class Queries {
  private readonly grammar = readFileSync(
    new URL("../../arc.ebnf", import.meta.url),
    "utf8",
  );
  private readonly examples = parse("few_shot", document(), examples);
  private readonly orientations = this.examples.map(orientations);
  private readonly implementations = this.examples.map((file) =>
    implementations(file, "few_shot"),
  );

  constructor(
    private readonly generate: (
      prompt: string,
      operation: Operation,
    ) => Promise<string>,
  ) {}

  private async ask<T>(
    operation: Operation,
    context: { query: object; [key: string]: unknown },
    schema: z.ZodType<T>,
  ): Promise<T> {
    const prompt = JSON.stringify({
      control_id: randomUUID(),
      operation,
      ...context,
      json_format: z.toJSONSchema(schema),
    });
    return parse(operation, await this.generate(prompt, operation), schema);
  }

  async induce(dataset: Pair[]): Promise<Rules> {
    const { result } = await this.ask(
      "induce",
      {
        grammar: this.grammar,
        few_shot: this.examples,
        query: {
          dataset: dataset.map(matrices),
          class_declaration: "<CLASS_DECLARATION>",
          declarations: "<DECLARATIONS>",
          output_canvas: "<OUTPUT_CANVAS>",
        },
      },
      z.strictObject({ result: RulesSchema }),
    );
    return result;
  }

  async segment(
    train: Train,
    pair: Pair,
    rejected: readonly unknown[],
  ): Promise<{ input_instance_matrix: Grid; output_instance_matrix: Grid }[]> {
    const { class_declaration, declarations, output_canvas } = train;
    const target = {
      input_instance_matrix: "<INPUT_INSTANCE_MATRIX>",
      output_instance_matrix: "<OUTPUT_INSTANCE_MATRIX>",
    };
    const instance = z.strictObject({
      input_instance_matrix: mask(pair.input_matrix),
      output_instance_matrix: mask(pair.output_matrix),
    });
    const { result } = await this.ask(
      "segment_train",
      {
        grammar: this.grammar,
        few_shot: this.examples,
        rejected_attempts: rejected,
        query: {
          dataset: [{ ...matrices(pair), instances: [target] }],
          class_declaration,
          declarations,
          output_canvas,
        },
      },
      z.strictObject({ result: z.array(instance) }),
    );
    return result;
  }

  async orientation(train: Train, input: Grid): Promise<number> {
    const { orientation } = await this.ask(
      "orientation",
      {
        few_shot: this.orientations,
        current: orientations(train),
        query: {
          matrix: Matrix.silhouette(Matrix.crop(input)),
          orientation: "<ORIENTATION>",
        },
      },
      z.strictObject({ orientation: z.number() }),
    );
    return orientation;
  }

  async implementation(
    train: Train,
    instance: Draft,
    orientation: number,
    phase: "train" | "synthesis" | "test",
  ): Promise<string> {
    const { instance_name, input_instance_matrix: input } = instance;
    const { x, y, width, height, volume } = Matrix.measure(input);
    const draft = {
      instance_name,
      input_instance_matrix: input,
      output_instance_matrix:
        phase === "train" ? instance.output_instance_matrix : undefined,
    };
    const { implementation } = await this.ask(
      "implementation",
      {
        grammar: this.grammar,
        few_shot: phase === "test" ? undefined : this.implementations,
        current: implementations(train, "current"),
        query: {
          dataset: [{ instances: [draft], implementation: "<IMPLEMENTATION>" }],
        },
        input_x: x,
        input_y: y,
        input_width: width,
        input_height: height,
        orientation,
        input_volume: volume,
      },
      z.strictObject({ implementation: CodeSchema }),
    );
    return implementation;
  }

  async segmentTest(
    train: Train,
    group: Grid,
    rejected: readonly unknown[],
  ): Promise<Grid[]> {
    const { class_declaration } = train;
    const target = {
      instance_crop_matrix: "<INPUT_INSTANCE_CROP_MATRIX>",
      instance_matrix: "<INSTANCE_MATRIX>",
    };
    const instance = z.strictObject({
      instance_crop_matrix: GridSchema,
      instance_matrix: mask(group),
    });
    const { result } = await this.ask(
      "segment_test",
      {
        grammar: this.grammar,
        current: {
          class_declaration,
          dataset: train.dataset.map(({ input_matrix, instances }) => ({
            ...groupInput(input_matrix),
            instances: instances?.map(groupInstance),
          })),
        },
        rejected_attempts: rejected,
        query: {
          class_declaration,
          dataset: [{ ...groupInput(group), instances: [target] }],
        },
      },
      z.strictObject({
        result: z.strictObject({ instances: z.array(instance) }),
      }),
    );
    return result.instances.map(({ instance_matrix }) => instance_matrix);
  }

  async render(train: Train, instance: Instance): Promise<Grid> {
    const { class_declaration, declarations, output_canvas } = train;
    const target = drawing(instance, "<OUTPUT_INSTANCE_MATRIX>");
    const { output_instance_matrix } = await this.ask(
      "render",
      {
        current: {
          class_declaration,
          declarations,
          output_canvas,
          dataset: train.dataset.map(({ instances }) => ({
            instances: instances?.map((item) =>
              drawing(item, Matrix.crop(item.output_instance_matrix)),
            ),
          })),
        },
        query: { dataset: [{ instances: [target] }] },
      },
      z.strictObject({ output_instance_matrix: GridSchema }),
    );
    return output_instance_matrix;
  }
}
