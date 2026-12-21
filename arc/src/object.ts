import { isDeepStrictEqual } from "node:util";
import { z } from "zod";
import * as llm from "./lib/llm.ts";
import * as Matrix from "./lib/Matrix.ts";
import * as nucleoid from "./lib/nucleoid";
import { InvalidJSON, modelEvents } from "./lib/response.ts";

const IMPLEMENTATION_ATTEMPTS = 3;
const implementationText = z.string().regex(/\S/);
const population = z.array(z.looseObject({}));
const colors = z.array(z.array(z.int().min(0).max(9)));
const gridField = /[(,]\s*grid\s*[:,=)]|\b(?:this|self)\.grid\b/;

async function orientation({ train, instance }) {
  const { orientation } = await llm.generate({
    operation: `Determining orientation · ${instance.instance_name}`,
    few_shot: (train) =>
      train.dataset
        .flat()
        .flatMap(({ instances }) => instances)
        .map(({ input_instance_matrix, input_value }) => ({
          matrix: Matrix.silhouette(Matrix.crop(input_instance_matrix)),
          orientation: input_value.orientation,
        })),
    messages: [
      {
        role: "assistant",
        content: JSON.stringify({
          current: train.dataset
            .flat()
            .filter(({ instances }) => instances)
            .flatMap(({ instances }) => instances)
            .filter(({ input_value }) => input_value)
            .map(({ input_instance_matrix, input_value }) => ({
              matrix: Matrix.silhouette(Matrix.crop(input_instance_matrix)),
              orientation: input_value.orientation,
            })),
        }),
      },
      {
        role: "user",
        content: JSON.stringify({
          query: {
            matrix: Matrix.silhouette(
              Matrix.crop(instance.input_instance_matrix)
            ),
            orientation: "<ORIENTATION>",
          },
          json_format: { orientation: "<ORIENTATION>" },
        }),
      },
    ],
  });

  return orientation;
}

async function implementation({
  few_shot = true,
  train,
  instance,
  input_matrix,
  orientation,
}) {
  const { matrix, ...bounds } = Matrix.measure(instance.input_instance_matrix);
  const { x, y, width, height, volume } = bounds;
  const few_shot_function = (train) => ({
    ...train,
    declarations: undefined,
    dataset: train.dataset.map(({ instances }) => ({
      instances: instances.map((instance) => ({
        ...instance,
        input_instance_matrix: Matrix.crop(instance.input_instance_matrix),
        output_instance_matrix: Matrix.crop(instance.output_instance_matrix),
      })),
    })),
  });
  const request = await llm.prepare({
    operation: `Generating implementation · ${instance.instance_name}`,
    few_shot: few_shot && few_shot_function,
    grammar: true,
    messages: [
      {
        role: "assistant",
        content: JSON.stringify({
          current: {
            ...train,
            declarations: undefined,
            dataset: train.dataset
              .filter(({ instances }) => instances)
              .map(({ instances }) => ({
                instances: instances
                  .filter(({ implementation }) => implementation)
                  .map((instance) => ({
                    ...instance,
                    input_matrix: Matrix.crop(instance.input_instance_matrix),
                    output_matrix: Matrix.crop(instance.output_instance_matrix),
                  })),
              })),
          },
        }),
      },
      {
        role: "user",
        content: JSON.stringify({
          query: {
            dataset: [
              {
                instances: [instance],
                implementation: "<IMPLEMENTATION>",
              },
            ],
          },
          input_x: x,
          input_y: y,
          input_width: width,
          input_height: height,
          orientation,
          input_volume: volume,
          json_format: { implementation: "<IMPLEMENTATION>" },
        }),
      },
    ],
  });

  if (request.adapter === "openrouter") {
    const { implementation } = await request.generate();
    return { implementation, input_value: undefined };
  }

  const { instance_name } = instance;
  if (!z.number().safeParse(orientation).success) {
    throw new Error(`Invalid input orientation for ${instance_name}`);
  }
  const expected = { id: instance_name, ...bounds, orientation };
  const corrections: { role: "user"; content: string }[] = [];
  let reason: string;
  for (let attempt: number = 1; attempt <= IMPLEMENTATION_ATTEMPTS; attempt++) {
    const result = await candidate({
      response: request.generate(corrections),
      attempt,
      class_declaration: train.class_declaration,
      input_matrix,
      expected,
      matrix,
    });
    if (result.accepted) return result.accepted;

    reason = result.diagnostic
      ? `Nucleoid ${JSON.stringify(result.diagnostic)}`
      : result.issues
          .map(({ code, path, expected, actual }) => {
            if (code === "grid_mismatch") return "grid differs from input crop";
            if (path[1]) return `${path[1]} ${actual} ≠ ${expected}`;
            return `${code} (expected ${expected}, got ${actual})`;
          })
          .join(" · ");
    modelEvents.emit(
      "implementation_rejected",
      instance_name,
      attempt,
      IMPLEMENTATION_ATTEMPTS,
      reason
    );
    if (attempt === IMPLEMENTATION_ATTEMPTS) break;
    corrections.push({
      role: "user",
      content: JSON.stringify({
        error: "invalid_implementation",
        instance_name,
        attempt,
        issues: result.issues,
        diagnostic: result.diagnostic,
      }),
    });
  }
  throw new Error(
    `Implementation for ${instance_name} failed after ${IMPLEMENTATION_ATTEMPTS} attempts: ${reason}`
  );
}

function issue(
  code: string,
  path: string[],
  expected: unknown,
  actual: unknown
) {
  return { code, path, expected, actual };
}

function observed(field: string, value: unknown) {
  if (value === undefined) return "missing";
  if (
    value === null ||
    (field !== "implementation" && Number.isFinite(value))
  ) {
    return value;
  }
  if (
    field === "id" &&
    typeof value === "string" &&
    /^o[\da-f]{12}(s\d+)?$/.test(value)
  ) {
    return value;
  }
  if (field === "grid" && colors.safeParse(value).success) return value;
  return Array.isArray(value) ? "array" : typeof value;
}

async function candidate({
  response,
  attempt,
  class_declaration,
  input_matrix,
  expected,
  matrix,
}) {
  const path = ["implementation"];
  try {
    const { implementation } = await response;
    if (!implementationText.safeParse(implementation).success) {
      const actual =
        typeof implementation === "string"
          ? "blank"
          : observed("implementation", implementation);
      return {
        issues: [issue("invalid_field", path, "nonempty_string", actual)],
      };
    }
    modelEvents.emit("instantiating", expected.id, attempt);
    const { objects } = await execute({
      class_declaration,
      declarations: [],
      input_matrix,
      instances: [{ implementation }],
    });
    const states = population.safeParse(objects);
    if (!states.success || states.data.length !== 1) {
      const count = states.success ? states.data.length : "invalid_population";
      return { issues: [issue("object_count", path, 1, count)] };
    }
    const [input_value] = states.data;
    const fields =
      "grid" in input_value || gridField.test(class_declaration)
        ? { ...expected, grid: matrix }
        : expected;
    const issues = Object.entries(fields)
      .filter(([field, value]) => !isDeepStrictEqual(input_value[field], value))
      .map(([field, value]) =>
        issue(
          `${field}_mismatch`,
          ["input_value", field],
          value,
          observed(field, input_value[field])
        )
      );
    return issues.length
      ? { issues }
      : { accepted: { implementation, input_value } };
  } catch (error: unknown) {
    if (error instanceof InvalidJSON) {
      return {
        issues: [issue("invalid_json", path, "json_object", error.actual)],
      };
    }
    if (error instanceof nucleoid.ProgramError) {
      return {
        issues: [
          issue("nucleoid_error", path, "Object", error.diagnostic.kind),
        ],
        diagnostic: error.diagnostic,
      };
    }
    throw error;
  }
}

async function execute({
  class_declaration,
  declarations,
  input_matrix,
  instances,
}) {
  const implementations = instances.map(({ implementation }) => implementation);

  const canvas_width: number = input_matrix[0].length;
  const canvas_height: number = input_matrix.length;
  const objects = await nucleoid.run(
    [
      `canvas_width = ${canvas_width}`,
      `canvas_height = ${canvas_height}`,
      class_declaration,
      ...declarations,
      ...implementations,
      "Object[:]",
    ].join("\n\n")
  );

  return { objects };
}

function attach({ objects, instances }) {
  objects.forEach((object) => {
    const found_instance = instances.find(
      ({ instance_name }) => object.id === instance_name
    );
    found_instance.output_value = object;
  });
}

export default { orientation, implementation, execute, attach };
