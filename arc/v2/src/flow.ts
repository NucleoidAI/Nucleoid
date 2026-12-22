import * as z from "zod";
import * as Matrix from "../../ref/src/lib/Matrix.ts";
import * as milestone from "../../ref/src/lib/milestone.ts";
import type { PipelineLog } from "../../ref/src/lib/pipeline-log.ts";
import { exceptionOf } from "../../ref/src/lib/run-log.ts";
import * as terminal from "../../ref/src/lib/terminal.ts";
import * as augmentation from "./augmentation.ts";
import * as nucleoid from "./nucleoid.ts";
import { Queries, QueryError, type Operation } from "./queries.ts";
import {
  messageOf,
  type Draft,
  type Encoded,
  type Grid,
  type Instance,
  type Mask,
  type Pair,
  type Problem,
  type Solution,
  type Train,
} from "./types.ts";
import type { Usage } from "./usage.ts";

const retries = 2;
const maxCanvasSide = 1_000;

interface Attempt {
  status: "REJECTED";
  dataset: { input_matrix: Grid; instances?: Mask[] };
  error: object;
}

export interface Trace {
  train: Train;
  attempts: Attempt[];
  test_instances: Instance[][];
}

export async function preview(puzzle_id: string, problem: Problem) {
  milestone.start({
    puzzle_id,
    version: await nucleoid.version(),
    train: problem.train,
    test_input_matrix: problem.test[0].input,
  });
  for (const [index, pair] of problem.test.entries()) {
    if (index > 0) terminal.grid(`Test input ${index + 1}`, pair.input);
  }
}

export function usage(tokens?: Usage) {
  const cached_tokens = tokens?.prompt_tokens_details?.cached_tokens;
  if (tokens) milestone.usage({ ...tokens, cached_tokens });
  if (cached_tokens !== 0) milestone.prompt_cache_alert({ cached_tokens });
}

export function compare(
  solution: Solution,
  test: { output?: Grid }[],
  start: number,
): number | undefined {
  let difference = 0;
  for (const [index, { output: result_matrix }] of solution.test.entries()) {
    const test_output_matrix = test[index].output;
    if (!test_output_matrix) {
      terminal.grid(`Result ${index + 1}`, result_matrix);
      continue;
    }
    milestone.comparison({ test_output_matrix, result_matrix });
    difference += Matrix.difference(result_matrix, test_output_matrix);
  }
  if (test.some((pair) => !pair.output)) return undefined;
  milestone.summary({ difference, duration: performance.now() - start });
  return difference;
}

function feedback(error: unknown) {
  if (error instanceof QueryError) return error.details;
  if (error instanceof z.ZodError) {
    const issues = error.issues.map(({ code, path }) => ({ code, path }));
    return { code: "invalid_state", issues };
  }
  const path = ["instances"];
  if (error instanceof nucleoid.NucleoidError) {
    return { code: "nucleoid_error", path, diagnostic: error.diagnostic };
  }
  return { code: "execution_failed", path };
}

class Flow {
  private index = 0;
  private readonly training: Attempt[] = [];

  constructor(
    private readonly train: Train,
    private readonly queries: Queries,
    private readonly signal: AbortSignal,
    private readonly log?: PipelineLog,
  ) {}

  private name(): string {
    return `o${String(this.index++).padStart(12, "0")}`;
  }

  private reject(
    phase: "learning" | "prediction",
    attempts: Attempt[],
    dataset: Attempt["dataset"],
    error: unknown,
  ) {
    const rejection = feedback(error);
    this.log?.rejected(error, rejection);
    this.signal.throwIfAborted();
    if (attempts.length >= retries) throw error;
    attempts.push({ status: "REJECTED", dataset, error: rejection });
    milestone.attempt_failed({
      phase,
      attempt_number: attempts.length,
      error: messageOf(error),
    });
  }

  private async encode(
    phase: "train" | "synthesis" | "test",
    canvas: Grid,
    draft: Draft,
  ): Promise<Encoded> {
    const { instance_name, input_instance_matrix } = draft;
    if (phase === "synthesis") this.log?.event("copy", draft);
    if (phase === "train") milestone.encoding_instance({ instance_name });
    const orientation = await this.queries.orientation(
      this.train,
      input_instance_matrix,
    );
    const implementation = await this.queries.implementation(
      this.train,
      draft,
      orientation,
      phase,
    );
    this.log?.event("implementation", { instance_name, implementation });
    if (phase === "test") {
      milestone.test_implementation_generated({
        instance_name,
        input_instance_matrix,
        implementation,
      });
    }
    if (phase !== "synthesis") {
      milestone.instantiating_instance({ instance_name });
    }
    const input_value = await nucleoid.instantiate(
      canvas,
      this.train,
      instance_name,
      implementation,
      phase === "synthesis",
    );
    const instance = { ...draft, implementation, input_value };
    if (phase === "synthesis") this.log?.event("copy_encoded", instance);
    else this.log?.encoded(instance);
    if (phase === "train") {
      milestone.instance_encoded({
        ...instance,
        output_instance_matrix: draft.output_instance_matrix,
      });
    } else if (phase === "test") {
      milestone.test_instance_encoded({ instance_name, input_value });
    }
    return instance;
  }

  private async learn(pair: Pair, pair_number: number) {
    const { input_matrix, output_matrix } = pair;
    for (;;) {
      const attempt_number = this.training.length + 1;
      const dataset: Attempt["dataset"] = { input_matrix };
      this.log?.attempt("learning", pair_number, attempt_number, input_matrix);
      milestone.segmenting_training_objects({
        attempt_number,
        pair_number,
        input_matrix,
        output_matrix,
      });
      try {
        const masks = await this.queries.segment(
          this.train,
          pair,
          this.training,
        );
        dataset.instances = masks;
        this.log?.segmented(masks);
        milestone.training_objects_segmented({ instances: masks });
        const encoded: Encoded[] = [];
        for (const mask of masks) {
          encoded.push(
            await this.encode("train", input_matrix, {
              ...mask,
              instance_name: this.name(),
            }),
          );
        }
        this.log?.checkpoint("execute");
        const { objects, instances } = await nucleoid.execute(
          input_matrix,
          this.train,
          encoded,
        );
        pair.instances = instances;
        this.log?.executed(instances);
        milestone.state({ phase: "learning", attempt_number, objects });
        return;
      } catch (error) {
        this.reject("learning", this.training, dataset, error);
      }
    }
  }

  private async draw(
    phase: "learning" | "prediction",
    canvas: Grid,
    instance: Instance,
  ): Promise<augmentation.Drawing> {
    this.log?.event("render", { instance_name: instance.instance_name });
    milestone.rendering_output({ phase, ...instance });
    const drawing = Matrix.crop(
      await this.queries.render(this.train, instance),
    );
    const { x, y } = instance.output_value;
    const rows = Math.max(canvas.length, y + drawing.length);
    const columns = Math.max(canvas[0].length, x + (drawing[0]?.length ?? 0));
    if (Math.max(rows, columns) > maxCanvasSide) {
      throw new Error("output_canvas_too_large");
    }
    const output_instance_matrix = Matrix.pad(
      drawing,
      canvas.length,
      canvas[0].length,
      x,
      y,
    );
    return { ...instance, output_instance_matrix };
  }

  private async synthesize(pair: Pair, pair_number: number) {
    const encoded: Encoded[] = [];
    for (const copy of augmentation.copies(pair)) {
      encoded.push(
        await this.encode("synthesis", copy.input_instance_matrix, copy),
      );
    }
    const canvas = encoded[0]?.input_instance_matrix ?? pair.input_matrix;
    this.log?.checkpoint("execute_copies");
    const { objects, instances } = await nucleoid.execute(
      canvas,
      this.train,
      encoded,
    );
    this.log?.event("copy_states", { objects });
    const validated: augmentation.Drawing[] = [];
    for (const instance of instances) {
      try {
        const drawing = await this.draw("learning", canvas, instance);
        const check = augmentation.validate(drawing);
        this.log?.event("copy_validation", { ...drawing, ...check });
        if (check.validated) {
          validated.push(drawing);
          milestone.synthesized_instance_validated({ pair_number, ...drawing });
        } else {
          milestone.synthesized_instance_rejected({
            ...drawing,
            output_measurement: check.output_measurement,
          });
        }
      } catch (error) {
        this.log?.event("copy_failed", {
          ...instance,
          exception: exceptionOf(error),
        });
        this.signal.throwIfAborted();
        milestone.synthesized_instance_failed({
          ...instance,
          error: messageOf(error),
        });
      }
    }
    if (validated.length === 0) return;
    const synthesized = augmentation.compose(validated, this.train);
    milestone.synthesized_dataset_validated({ pair_number, ...synthesized });
    return synthesized;
  }

  private async testObjects(input: Grid, attempts: Attempt[], test: number) {
    for (;;) {
      const attempt_number = attempts.length + 1;
      this.log?.attempt("prediction", test, attempt_number, input);
      milestone.segmenting_test_input({ attempt_number });
      const partial_matrices: Grid[] = Matrix.separate(input, 8, false, 0);
      this.log?.event("test_input_separated", { partial_matrices });
      milestone.test_input_separated({
        test_input_matrix: input,
        partial_matrices,
      });
      const masks: Mask[] = [];
      for (const group of partial_matrices) {
        const grids = await this.queries.segmentTest(this.train, group, [
          ...this.training,
          ...attempts,
        ]);
        const instances = grids.map((input_instance_matrix) => ({
          input_instance_matrix,
        }));
        masks.push(...instances);
        this.log?.event("test_group", { instances });
      }
      this.log?.segmented(masks);
      milestone.test_input_segmented({ instances: masks });
      const encoded: Encoded[] = [];
      for (const mask of masks) {
        encoded.push(
          await this.encode("test", input, {
            ...mask,
            instance_name: this.name(),
          }),
        );
      }
      try {
        this.log?.checkpoint("execute");
        const { objects, instances } = await nucleoid.execute(
          input,
          this.train,
          encoded,
        );
        this.log?.executed(instances);
        milestone.state({ phase: "prediction", attempt_number, objects });
        return instances;
      } catch (error) {
        this.reject(
          "prediction",
          attempts,
          { input_matrix: input, instances: masks },
          error,
        );
      }
    }
  }

  async run(inputs: Problem["test"]) {
    for (const [index, pair] of this.train.dataset.entries()) {
      await this.learn(pair, index + 1);
    }
    milestone.synthesizing_training_dataset();
    const extra: Pair[] = [];
    this.log?.checkpoint("synthesis", { synthesized: extra });
    for (const [index, pair] of this.train.dataset.entries()) {
      const source = { pair_number: index + 1, variation: 0 };
      this.log?.event("synthesis", source);
      try {
        const synthesized = await this.synthesize(pair, extra.length + 1);
        if (synthesized) {
          extra.push(synthesized);
          this.log?.event("synthesized", {
            ...source,
            index: extra.length - 1,
          });
        }
      } catch (error) {
        this.log?.event("synthesis_failed", {
          ...source,
          exception: exceptionOf(error),
        });
        this.signal.throwIfAborted();
        milestone.synthesis_failed({
          pair_number: index + 1,
          error: messageOf(error),
        });
      }
    }
    milestone.training_dataset_synthesized({ dataset: extra });
    this.train.dataset.push(...extra);

    const trace: Trace = {
      train: this.train,
      attempts: [...this.training],
      test_instances: [],
    };
    const solution: Solution = { test: [] };
    for (const [index, { input }] of inputs.entries()) {
      milestone.prediction();
      const attempts: Attempt[] = [];
      const objects = await this.testObjects(input, attempts, index + 1);
      const instances: augmentation.Drawing[] = [];
      let result = Matrix.pad([], input.length, input[0].length, 0, 0);
      for (const object of objects) {
        const drawing = await this.draw("prediction", input, object);
        instances.push(drawing);
        this.log?.rendered(index + 1, instances.length - 1, drawing);
        result = Matrix.merge(result, drawing.output_instance_matrix);
      }
      milestone.test_output_composed({ instances });
      const output = Matrix.canvas(result, this.train.output_canvas);
      solution.test.push({ output });
      this.log?.prediction(index + 1, output);
      trace.attempts.push(...attempts);
      trace.test_instances.push(instances);
    }
    return { solution, trace };
  }
}

export async function solve(
  problem: Problem,
  signal: AbortSignal,
  generate: (prompt: string, operation: Operation) => Promise<string>,
  log?: PipelineLog,
) {
  log?.checkpoint("induction");
  milestone.learning();
  milestone.inducing_declarations();
  const queries = new Queries(generate);
  const dataset = problem.train.map(({ input, output }) => ({
    input_matrix: input,
    output_matrix: output,
  }));
  const rules = await queries.induce(dataset);
  const train = { dataset, ...rules };
  log?.checkpoint("declarations", { train });
  milestone.declarations_induced({
    declarations: [rules.class_declaration, ...rules.declarations],
    output_canvas: rules.output_canvas,
  });
  return new Flow(train, queries, signal, log).run(problem.test);
}
