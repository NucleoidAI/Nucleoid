import * as learning from "./learning";
import * as prediction from "./prediction";
import * as Matrix from "./lib/Matrix";
import * as nucleoid from "./lib/nucleoid";
import * as milestone from "./lib/milestone.ts";
import arc_dataset from "./lib/arc_dataset.ts";
import fs from "node:fs/promises";
import augmentation from "./augmentation.ts";
import object from "./object.ts";

// Genesis puzzle_id: 3aa6fb7a
export async function start(puzzle_id: string = "9af7a82c") {
  const { arc_train, test_input_matrix, test_output_matrix } =
    await arc_dataset.load(puzzle_id);

  const train = {
    dataset: arc_train.map(({ input, output }) => ({
      input_matrix: input,
      output_matrix: output,
      instances: undefined,
    })),
    class_declaration: undefined,
    declarations: undefined,
    output_canvas: undefined,
  };

  const startedAt: number = performance.now();

  milestone.start({
    version: await nucleoid.version(),
    puzzle_id,
    train: arc_train,
    test_input_matrix,
  });

  milestone.learning();

  let instance_index: number = 0;
  const next_instance_name = (): string =>
    `o${String(instance_index++).padStart(12, "0")}`;

  const { class_declaration, declarations, output_canvas } =
    await learning.induce({
      train,
    });

  train.class_declaration = class_declaration;
  train.declarations = declarations;
  train.output_canvas = output_canvas;

  const train_attempts = [];

  for (let success = false; !success; ) {
    const attempt_number: number = train_attempts.length + 1;
    const attempt = {
      class_declaration: undefined,
      declarations: undefined,
      output_canvas: undefined,
      error: undefined,
    };

    try {
      for (const [index, dataset] of train.dataset.entries()) {
        const { instances } = await learning.segment({
          attempt_number,
          pair_number: index + 1,
          attempts: train_attempts,
          train: { ...train, dataset: [dataset] },
        });

        for (const instance of instances) {
          await learning.encode({
            instance_name: next_instance_name(),
            train,
            input_matrix: dataset.input_matrix,
            instance,
          });
        }

        await object.execute({
          phase: "learning",
          attempt_number,
          class_declaration,
          declarations,
          input_matrix: dataset.input_matrix,
          instances,
        });

        dataset.instances = instances;
      }

      success = true;
    } catch (error) {
      if (train_attempts.length === 2) {
        throw error;
      }

      attempt.error = error.message;
      train_attempts.push(attempt);
      milestone.attempt_failed({
        phase: "learning",
        attempt_number,
        error: attempt.error,
      });
    }
  }

  milestone.synthesizing_training_dataset();

  await augmentation.synthesize({ train });

  milestone.prediction();

  let result_matrix = Array.from({ length: test_input_matrix.length }, () =>
    Array(test_input_matrix[0].length).fill(0)
  );

  let test_instances = [];
  const test_attempts = [];

  for (let success = false; !success; ) {
    const attempt_number: number = test_attempts.length + 1;
    test_instances = [];

    const attempt = {
      instances: undefined,
      error: undefined,
    };

    const { instances } = await prediction.segment({
      attempt_number,
      train,
      test_input_matrix,
    });

    attempt.instances = instances;

    for (const { input_instance_matrix } of instances) {
      const instance_name: string = next_instance_name();

      const { implementation, input_value } = await prediction.encode({
        train,
        test_input_matrix,
        instance_name,
        input_instance_matrix,
      });

      test_instances.push({
        instance_name,
        implementation,
        input_value,
        input_instance_matrix,
      });
    }

    try {
      await object.execute({
        phase: "prediction",
        attempt_number,
        class_declaration,
        declarations,
        input_matrix: test_input_matrix,
        instances: test_instances,
      });

      success = true;
    } catch (error) {
      if (test_attempts.length === 2) {
        throw error;
      }
      attempt.error = error.message;
      test_attempts.push(attempt);
      milestone.attempt_failed({
        phase: "prediction",
        attempt_number,
        error: attempt.error,
      });
    }
  }

  //

  for (const input_instance of test_instances) {
    const { output_instance_matrix } = await prediction.render({
      phase: "prediction",
      test_input_matrix,
      train,
      instance: input_instance,
    });

    input_instance.output_instance_matrix = output_instance_matrix;

    result_matrix = Matrix.merge(result_matrix, output_instance_matrix);
  }

  milestone.test_output_composed({ instances: test_instances });

  result_matrix = Matrix.canvas(result_matrix, output_canvas);

  milestone.comparison({ test_output_matrix, result_matrix });

  const difference: number = Matrix.difference(
    result_matrix,
    test_output_matrix
  );

  milestone.summary({ difference, duration: performance.now() - startedAt });

  const debug = {
    puzzle_id,
    train,
    attempts: train_attempts,
    test_instances,
    test_input_matrix,
    test_output_matrix,
    result_matrix,
    difference,
  };

  await fs.mkdir("logs", { recursive: true });
  await fs.writeFile(
    `logs/${puzzle_id}.log.json`,
    JSON.stringify(debug, null, 2)
  );

  return difference;
}
