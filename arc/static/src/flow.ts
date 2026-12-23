import * as learning from "./learning";
import * as prediction from "./prediction";
import * as Matrix from "./lib/Matrix";
import * as nucleoid from "./lib/nucleoid";
import * as milestone from "./lib/milestone.ts";
import arc_dataset from "./lib/arc_dataset.ts";
import { join } from "node:path";
import config from "../../arc.config.json";
import augmentation from "./augmentation.ts";
import object from "./object.ts";
import { PipelineLog, pipeline } from "./lib/pipeline-log.ts";
import { exceptionOf } from "./lib/run-log.ts";

// Genesis puzzle_id: 3aa6fb7a
export async function start(puzzle_id: string = config.puzzle_id) {
  const log = new PipelineLog(
    "static",
    puzzle_id,
    join(__dirname, "..", "..", "logs")
  );
  try {
    return await pipeline.run(log, solve, puzzle_id, log);
  } catch (error) {
    log.fail(error);
    throw error;
  }
}

async function solve(puzzle_id: string, log: PipelineLog) {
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

  log.puzzle(train, [test_input_matrix]);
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

  milestone.inducing_declarations();
  log.checkpoint("induction");

  const { class_declaration, declarations, output_canvas } =
    await learning.induce({
      train,
    });

  train.class_declaration = class_declaration;
  train.declarations = declarations;
  train.output_canvas = output_canvas;
  log.checkpoint("declarations");

  milestone.declarations_induced({
    declarations: [class_declaration, ...declarations],
    output_canvas,
  });

  const train_attempts = [];

  for (const [index, dataset] of train.dataset.entries()) {
    for (let success = false; !success; ) {
      const attempt_number: number = train_attempts.length + 1;
      log.attempt("learning", index + 1, attempt_number, dataset.input_matrix);
      const attempt = {
        dataset: {
          input_matrix: undefined,
          instances: undefined,
        },
        status: undefined,
        error: undefined,
      };

      try {
        milestone.segmenting_training_objects({
          attempt_number,
          pair_number: index + 1,
          input_matrix: dataset.input_matrix,
          output_matrix: dataset.output_matrix,
        });

        const { instances } = await learning.segment({
          attempts: train_attempts,
          train: { ...train, dataset: [dataset] },
        });

        attempt.dataset.input_matrix = dataset.input_matrix;
        attempt.dataset.instances = instances;
        log.segmented(instances);

        milestone.training_objects_segmented({ instances });

        for (const instance of instances) {
          const instance_name: string = next_instance_name();

          milestone.encoding_instance({ instance_name });

          const { implementation } = await learning.encode({
            instance_name,
            train,
            instance,
          });

          log.event("implementation", { instance_name, implementation });
          milestone.instantiating_instance({ instance_name });

          const { input_value } = await learning.instantiate({
            train,
            input_matrix: dataset.input_matrix,
            instance,
            implementation,
          });

          log.encoded(instance);
          milestone.instance_encoded({
            instance_name,
            input_instance_matrix: instance.input_instance_matrix,
            output_instance_matrix: instance.output_instance_matrix,
            implementation,
            input_value,
          });
        }

        log.checkpoint("execute");
        const { objects } = await object.execute({
          class_declaration,
          declarations,
          input_matrix: dataset.input_matrix,
          instances,
        });

        log.event("states", { objects });
        milestone.state({ phase: "learning", attempt_number, objects });

        object.attach({ objects, instances });

        dataset.instances = instances;
        log.executed(instances);
        success = true;
      } catch (error) {
        log.rejected(error);
        if (train_attempts.length === 2) {
          throw error;
        }

        attempt.status = "REJECTED";
        attempt.error = error.message;
        train_attempts.push(attempt);
        milestone.attempt_failed({
          phase: "learning",
          attempt_number,
          error: attempt.error,
        });
      }
    }
  }

  milestone.synthesizing_training_dataset();

  const validated_dataset = [];
  log.checkpoint("synthesis", { synthesized: validated_dataset });

  for (const [pair_index, dataset] of train.dataset.entries()) {
    for (const [index, routine] of augmentation.routines.entries()) {
      const source = { pair_number: pair_index + 1, variation: index };
      log.event("synthesis", { ...source, routine });
      try {
        const { instances: potential_instances } =
          await augmentation.synthesize({
            train,
            dataset,
            index,
            routine,
          });

        const validated_instances = [];

        for (const potential_instance of potential_instances) {
          log.event("render", {
            instance_name: potential_instance.instance_name,
          });
          milestone.rendering_output({
            phase: "learning",
            instance_name: potential_instance.instance_name,
            input_instance_matrix: potential_instance.input_instance_matrix,
            output_value: potential_instance.output_value,
          });

          try {
            const { output_instance_matrix } = await prediction.render({
              test_input_matrix: potential_instance.input_instance_matrix,
              train,
              instance: potential_instance,
            });

            potential_instance.output_instance_matrix = output_instance_matrix;

            const { validated, output_measurement } = augmentation.validate({
              instance: potential_instance,
            });

            log.event("copy_validation", {
              ...source,
              ...potential_instance,
              validated,
              output_measurement,
            });
            if (validated) {
              validated_instances.push(potential_instance);
              milestone.synthesized_instance_validated({
                pair_number: validated_dataset.length + 1,
                ...potential_instance,
              });
            } else {
              milestone.synthesized_instance_rejected({
                ...potential_instance,
                output_measurement,
              });
            }
          } catch (error) {
            log.event("copy_failed", {
              ...source,
              ...potential_instance,
              exception: exceptionOf(error),
            });
            milestone.synthesized_instance_failed({
              ...potential_instance,
              error: error.message,
            });
          }
        }

        if (validated_instances.length > 0) {
          const synthesized_dataset = augmentation.compose({
            instances: validated_instances,
            output_canvas,
          });

          validated_dataset.push(synthesized_dataset);
          log.event("synthesized", {
            ...source,
            index: validated_dataset.length - 1,
          });
          milestone.synthesized_dataset_validated({
            pair_number: validated_dataset.length,
            input_matrix: synthesized_dataset.input_matrix,
            output_matrix: synthesized_dataset.output_matrix,
          });
        }
      } catch (error) {
        log.event("synthesis_failed", {
          ...source,
          exception: exceptionOf(error),
        });
        milestone.synthesis_failed({
          pair_number: pair_index + 1,
          error: error.message,
        });
      }
    }
  }

  milestone.training_dataset_synthesized({ dataset: validated_dataset });

  train.dataset.push(...validated_dataset);
  log.checkpoint("prediction");

  milestone.prediction();

  let result_matrix = Array.from({ length: test_input_matrix.length }, () =>
    Array(test_input_matrix[0].length).fill(0)
  );

  let test_instances = [];
  const test_attempts = [];

  for (let success = false; !success; ) {
    const attempt_number: number = test_attempts.length + 1;
    test_instances = [];
    log.attempt("prediction", 1, attempt_number, test_input_matrix);

    const attempt = {
      dataset: {
        input_matrix: undefined,
        instances: undefined,
      },
      status: undefined,
      error: undefined,
    };

    milestone.segmenting_test_input({ attempt_number });

    const { partial_matrices } = prediction.separate({ test_input_matrix });

    log.event("test_input_separated", { partial_matrices });
    milestone.test_input_separated({ test_input_matrix, partial_matrices });

    const { instances } = await prediction.segment({
      attempts: [...train_attempts, ...test_attempts],
      train,
      partial_matrices,
    });

    log.segmented(instances);
    milestone.test_input_segmented({ instances });

    attempt.dataset.input_matrix = test_input_matrix;
    attempt.dataset.instances = instances;

    for (const { input_instance_matrix } of instances) {
      const instance_name: string = next_instance_name();

      const { implementation } = await prediction.encode({
        train,
        instance_name,
        input_instance_matrix,
      });

      log.event("implementation", { instance_name, implementation });
      milestone.test_implementation_generated({
        instance_name,
        input_instance_matrix,
        implementation,
      });
      milestone.instantiating_instance({ instance_name });

      const { input_value } = await prediction.instantiate({
        train,
        test_input_matrix,
        implementation,
      });

      const instance = {
        instance_name,
        implementation,
        input_value,
        input_instance_matrix,
      };
      test_instances.push(instance);
      log.encoded(instance);
      milestone.test_instance_encoded({ instance_name, input_value });
    }

    try {
      log.checkpoint("execute");
      const { objects } = await object.execute({
        class_declaration,
        declarations,
        input_matrix: test_input_matrix,
        instances: test_instances,
      });

      log.event("states", { objects });
      milestone.state({ phase: "prediction", attempt_number, objects });

      object.attach({ objects, instances: test_instances });

      log.executed(test_instances);
      success = true;
    } catch (error) {
      log.rejected(error);
      if (test_attempts.length === 2) {
        throw error;
      }
      attempt.status = "REJECTED";
      attempt.error = error.message;
      test_attempts.push(attempt);
      milestone.attempt_failed({
        phase: "prediction",
        attempt_number,
        error: attempt.error,
      });
    }
  }

  for (const [index, input_instance] of test_instances.entries()) {
    log.event("render", { instance_name: input_instance.instance_name });
    milestone.rendering_output({
      phase: "prediction",
      instance_name: input_instance.instance_name,
      input_instance_matrix: input_instance.input_instance_matrix,
      output_value: input_instance.output_value,
    });

    const { output_instance_matrix } = await prediction.render({
      test_input_matrix,
      train,
      instance: input_instance,
    });

    input_instance.output_instance_matrix = output_instance_matrix;
    log.rendered(1, index, input_instance);

    result_matrix = Matrix.merge(result_matrix, output_instance_matrix);
  }

  milestone.test_output_composed({ instances: test_instances });

  result_matrix = Matrix.canvas(result_matrix, output_canvas);
  log.prediction(1, result_matrix);

  milestone.comparison({ test_output_matrix, result_matrix });

  const difference: number = Matrix.difference(
    result_matrix,
    test_output_matrix
  );

  milestone.summary({ difference, duration: performance.now() - startedAt });

  log.complete({ test_output_matrix, difference });
  return difference;
}
