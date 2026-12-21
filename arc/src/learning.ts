import * as nucleoid from "./lib/nucleoid";
import * as llm from "./lib/llm";
import * as Matrix from "./lib/Matrix.ts";
import object from "./object.ts";

export async function induce({ train }) {
  const result = {
    class_declaration: "<CLASS_DECLARATION>",
    declarations: "<DECLARATIONS>",
    output_canvas: "<OUTPUT_CANVAS>",
  };
  const {
    result: { class_declaration, declarations, output_canvas },
  } = await llm.generate({
    operation: "Inducing declarations",
    grammar: true,
    messages: [
      {
        role: "user",
        content: JSON.stringify({
          query: { ...train, ...result },
          json_format: { result },
        }),
      },
    ],
  });

  return { class_declaration, declarations, output_canvas };
}

export async function segment({ train, pair_number }) {
  const result = [
    {
      input_instance_matrix: "<INPUT_INSTANCE_MATRIX>",
      output_instance_matrix: "<OUTPUT_INSTANCE_MATRIX>",
    },
  ];
  const { result: instances } = await llm.generate({
    operation: `Segmenting training pair ${pair_number}`,
    grammar: true,
    messages: [
      {
        role: "user",
        content: JSON.stringify({
          query: {
            ...train,
            dataset: train.dataset.map((dataset) => ({
              ...dataset,
              instances: result,
            })),
          },
          json_format: { result },
        }),
      },
    ],
  });

  return { instances };
}

export async function encode({ instance_name, train, instance }) {
  instance.instance_name = instance_name;

  const { x, y, width, height, volume } = Matrix.measure(
    instance.input_instance_matrix
  );

  const orientation = await object.orientation({ train, instance });

  const implementation = await object.implementation({
    train,
    instance,
    x,
    y,
    width,
    height,
    orientation,
    volume,
  });

  return { implementation };
}

export async function instantiate({
  train,
  input_matrix,
  instance,
  implementation,
}) {
  const canvas_width: number = input_matrix[0].length;
  const canvas_height: number = input_matrix.length;
  const input_value = await nucleoid.run(
    [
      `canvas_width = ${canvas_width}`,
      `canvas_height = ${canvas_height}`,
      train.class_declaration,
      implementation,
    ].join("\n\n")
  );

  instance.implementation = implementation;
  instance.input_value = input_value;

  return { input_value };
}
