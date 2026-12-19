import { AttemptLedger } from "./attempts.ts";
import { recover, retry, timed, unretryable } from "./core/decorators/index.ts";
import { messageOf } from "./core/errors.ts";
import type { PuzzleSource } from "./data/puzzles.ts";
import { frame } from "./domain/canvas.ts";
import { blank, difference, merge, type Grid } from "./domain/matrix.ts";
import {
  assertLearned,
  type Attempt,
  type Instance,
  type LearnedPair,
  type LearnedTrainingSet,
  type InducedTrainingSet,
  type ObjectState,
  type Puzzle,
  type RenderedInstance,
  type RenderedTestInstance,
  type RunRecord,
  type SynthesizedInstance,
  type TestInstance,
  type TrainingPair,
  type TrainingSet,
} from "./domain/model.ts";
import { InstanceNames } from "./domain/names.ts";
import type { NucleoidRuntime } from "./nucleoid/runtime.ts";
import { attach, canvasOf, type Canvas, type World } from "./nucleoid/world.ts";
import type { Journal } from "./reporting/journal.ts";
import type { Milestones } from "./reporting/milestones.ts";
import { compose, validate } from "./stages/augmentation/pair.ts";
import type {
  Inducer,
  Renderer,
  Separator,
  Synthesizer,
  TestSegmenter,
  TrainingSegmenter,
} from "./stages/contracts.ts";
import type { Encoder } from "./stages/encoding/encoder.ts";

export interface FlowServices {
  readonly puzzles: PuzzleSource;
  readonly runtime: NucleoidRuntime;
  readonly world: World;
  readonly milestones: Milestones;
  readonly journal: Journal;
  readonly inducer: Inducer;
  readonly trainingSegmenter: TrainingSegmenter;
  readonly encoder: Encoder;
  readonly synthesizer: Synthesizer;
  readonly separator: Separator;
  readonly testSegmenter: TestSegmenter;
  readonly renderer: Renderer;
}

/** One variation of one training pair, and where its synthesized pair goes. */
interface Variation {
  train: LearnedTrainingSet;
  pair: LearnedPair;
  pair_number: number;
  variation: number;
  synthesized: LearnedPair[];
}

/** How many attempts each phase may take. */
export interface FlowLimits {
  readonly learning: number;
  readonly prediction: number;
}

/**
 * One run of the solver on one puzzle: learn a world model from the training
 * pairs, apply it to the test input, and compare the result with the expected
 * output. The flow orders the stages and calls every milestone, just before
 * or after the step it marks; the stages themselves display nothing.
 *
 * A flow keeps the attempts and object names of its run, so each run takes a
 * flow of its own.
 */
export class Flow {
  private readonly names = new InstanceNames();
  private readonly trainAttempts: AttemptLedger;
  private readonly testAttempts: AttemptLedger;

  constructor(
    private readonly services: FlowServices,
    limits: FlowLimits,
  ) {
    this.trainAttempts = new AttemptLedger(limits.learning);
    this.testAttempts = new AttemptLedger(limits.prediction);
  }

  /** Solves the puzzle and returns how many cells of the result are wrong. */
  async run(puzzle_id: string): Promise<number> {
    const puzzle: Puzzle = await this.services.puzzles.load(puzzle_id);
    const record: RunRecord = await this.solve(puzzle_id, puzzle);

    await this.services.journal.write(record);

    return record.difference;
  }

  @timed<Flow, RunRecord>((flow, duration, record) => {
    flow.services.milestones.summary({
      difference: record.difference,
      duration,
    });
  })
  private async solve(puzzle_id: string, puzzle: Puzzle): Promise<RunRecord> {
    const { milestones, runtime } = this.services;
    const test_input_matrix: Grid = puzzle.test.input;

    const train: TrainingSet = {
      dataset: puzzle.train.map(({ input, output }) => ({
        input_matrix: input,
        output_matrix: output,
        instances: undefined,
      })),
      class_declaration: undefined,
      declarations: undefined,
      output_canvas: undefined,
    };

    milestones.start({
      version: await runtime.version(),
      puzzle_id,
      train: puzzle.train,
      test_input_matrix,
    });

    milestones.learning();

    const learned: LearnedTrainingSet = await this.learn(train);

    await this.augment(learned);

    milestones.prediction();

    const test_instances: TestInstance[] = await this.predictObjects(
      learned,
      test_input_matrix,
    );

    const result_matrix: Grid = await this.composeOutput(
      learned,
      test_input_matrix,
      test_instances,
    );

    // The prediction is frozen; only now is the expected output read.
    const test_output_matrix: Grid = puzzle.test.output;

    milestones.comparison({ test_output_matrix, result_matrix });

    return {
      puzzle_id,
      train,
      attempts: [...this.trainAttempts.rejected, ...this.testAttempts.rejected],
      test_instances,
      test_input_matrix,
      test_output_matrix,
      result_matrix,
      difference: difference(result_matrix, test_output_matrix),
    };
  }

  /** Induces the world model, then learns the objects of every training pair. */
  private async learn(train: TrainingSet): Promise<LearnedTrainingSet> {
    const { milestones, inducer } = this.services;

    milestones.inducingDeclarations();

    const { class_declaration, declarations, output_canvas } =
      await inducer.induce(train);

    milestones.declarationsInduced({
      declarations: [class_declaration, ...declarations],
      output_canvas,
    });

    const induced: InducedTrainingSet = Object.assign(train, {
      class_declaration,
      declarations,
      output_canvas,
    });

    for (const [index, pair] of induced.dataset.entries()) {
      await this.learnPair(induced, pair, index + 1);
    }

    assertLearned(induced);
    return induced;
  }

  /**
   * Segments a training pair into objects, encodes each one and runs the
   * rules over them. A failure anywhere rejects the attempt, and the pair is
   * segmented again with every rejected attempt in view.
   */
  @retry<Flow>({
    attempts: (flow) => flow.trainAttempts.remaining,
    onRetry: (flow, { error }) => {
      flow.services.milestones.attemptFailed({
        phase: "learning",
        ...flow.trainAttempts.reject(error),
      });
    },
  })
  private async learnPair(
    train: InducedTrainingSet,
    pair: TrainingPair,
    pair_number: number,
  ): Promise<void> {
    const { milestones, trainingSegmenter, encoder, world } = this.services;
    const attempt_number: number = this.trainAttempts.number;
    const attempt: Attempt = this.trainAttempts.open();
    const canvas: Canvas = canvasOf(pair.input_matrix);

    milestones.segmentingTrainingObjects({
      attempt_number,
      pair_number,
      input_matrix: pair.input_matrix,
      output_matrix: pair.output_matrix,
    });

    const segmented = await trainingSegmenter.segment({
      attempts: this.trainAttempts.rejected,
      train: { ...train, dataset: [pair] },
    });

    attempt.dataset.input_matrix = pair.input_matrix;
    attempt.dataset.instances = segmented;

    milestones.trainingObjectsSegmented({ instances: segmented });

    const instances: Instance[] = [];

    for (const segment of segmented) {
      const instance_name: string = this.names.next();

      milestones.encodingInstance({ instance_name });

      // A segmented object grows into an instance in place, key by key: the
      // rejected attempt and the training pair both hold this very object.
      const named = Object.assign(segment, { instance_name });

      const implementation: string = await encoder.encode({
        train,
        instance: named,
        few_shot: true,
      });

      milestones.instantiatingInstance({ instance_name });

      const input_value: ObjectState = await world.instantiate(
        canvas,
        train.class_declaration,
        implementation,
      );

      const instance: Instance = Object.assign(named, {
        implementation,
        input_value,
      });

      milestones.instanceEncoded({
        instance_name,
        input_instance_matrix: instance.input_instance_matrix,
        output_instance_matrix: instance.output_instance_matrix,
        implementation,
        input_value,
      });

      instances.push(instance);
    }

    const objects: ObjectState[] = await world.execute(
      canvas,
      train.class_declaration,
      train.declarations,
      instances.map(({ implementation }) => implementation),
    );

    milestones.state({ phase: "learning", attempt_number, objects });

    attach(objects, instances);

    pair.instances = instances;
  }

  /** Synthesizes further training pairs from every variation of each pair. */
  private async augment(train: LearnedTrainingSet): Promise<void> {
    const { milestones, synthesizer } = this.services;

    milestones.synthesizingTrainingDataset();

    const synthesized: LearnedPair[] = [];

    for (const [index, pair] of train.dataset.entries()) {
      for (let variation = 0; variation < synthesizer.variations; variation++) {
        await this.synthesizePair({
          train,
          pair,
          pair_number: index + 1,
          variation,
          synthesized,
        });
      }
    }

    milestones.trainingDatasetSynthesized({ dataset: synthesized });

    train.dataset.push(...synthesized);
  }

  /**
   * Synthesizes one variation of a training pair and keeps the instances
   * whose rendered output agrees with their output state, as one new pair.
   * Synthesis never retries: a failure drops the variation and the run goes on.
   */
  @recover<Flow, [Variation], void>((flow, error, { pair_number }) => {
    flow.services.milestones.synthesisFailed({
      pair_number,
      error: messageOf(error),
    });
  })
  private async synthesizePair({
    train,
    pair,
    variation,
    synthesized,
  }: Variation): Promise<void> {
    const { milestones, synthesizer } = this.services;

    const potential: SynthesizedInstance[] = await synthesizer.synthesize({
      train,
      pair,
      variation,
    });

    const validated: RenderedInstance[] = [];

    for (const instance of potential) {
      milestones.renderingOutput({
        phase: "learning",
        instance_name: instance.instance_name,
        input_instance_matrix: instance.input_instance_matrix,
        output_value: instance.output_value,
      });

      const rendered: RenderedInstance | undefined =
        await this.renderSynthesized(train, instance, synthesized.length + 1);

      if (rendered) {
        validated.push(rendered);
      }
    }

    if (validated.length > 0) {
      const synthesized_pair: LearnedPair = compose({
        instances: validated,
        output_canvas: train.output_canvas,
      });

      synthesized.push(synthesized_pair);
      milestones.synthesizedDatasetValidated({
        pair_number: synthesized.length,
        input_matrix: synthesized_pair.input_matrix,
        output_matrix: synthesized_pair.output_matrix,
      });
    }
  }

  /**
   * Renders a synthesized instance's output and validates it. A failure drops
   * the instance alone; the rest of its pair goes on.
   */
  @recover<
    Flow,
    [LearnedTrainingSet, SynthesizedInstance, number],
    RenderedInstance | undefined
  >((flow, error, _train, instance) => {
    flow.services.milestones.synthesizedInstanceFailed({
      ...instance,
      error: messageOf(error),
    });
    return undefined;
  })
  private async renderSynthesized(
    train: LearnedTrainingSet,
    instance: SynthesizedInstance,
    pair_number: number,
  ): Promise<RenderedInstance | undefined> {
    const { milestones, renderer } = this.services;

    const output_instance_matrix: Grid = await renderer.render({
      canvas: instance.input_instance_matrix,
      train,
      instance,
    });

    const rendered: RenderedInstance = Object.assign(instance, {
      output_instance_matrix,
    });

    const { validated, output_measurement } = validate(rendered);

    if (!validated) {
      milestones.synthesizedInstanceRejected({
        ...rendered,
        output_measurement,
      });
      return undefined;
    }

    milestones.synthesizedInstanceValidated({ pair_number, ...rendered });
    return rendered;
  }

  /**
   * Segments the test input into objects, encodes each one and runs the rules
   * over them. Only a failure of the rules rejects the attempt and segments
   * the input again; a failure while segmenting or encoding ends the run.
   */
  @retry<Flow>({
    attempts: (flow) => flow.testAttempts.remaining,
    onRetry: (flow, { error }) => {
      flow.services.milestones.attemptFailed({
        phase: "prediction",
        ...flow.testAttempts.reject(error),
      });
    },
  })
  private async predictObjects(
    train: LearnedTrainingSet,
    test_input_matrix: Grid,
  ): Promise<TestInstance[]> {
    const { milestones, world } = this.services;
    const attempt_number: number = this.testAttempts.number;
    const attempt: Attempt = this.testAttempts.open();

    const test_instances: TestInstance[] = await this.encodeTestInput(
      train,
      test_input_matrix,
      attempt,
      attempt_number,
    ).catch(unretryable);

    const objects: ObjectState[] = await world.execute(
      canvasOf(test_input_matrix),
      train.class_declaration,
      train.declarations,
      test_instances.map(({ implementation }) => implementation),
    );

    milestones.state({ phase: "prediction", attempt_number, objects });

    attach(objects, test_instances);

    return test_instances;
  }

  private async encodeTestInput(
    train: LearnedTrainingSet,
    test_input_matrix: Grid,
    attempt: Attempt,
    attempt_number: number,
  ): Promise<TestInstance[]> {
    const { milestones, separator, testSegmenter, encoder, world } =
      this.services;
    const canvas: Canvas = canvasOf(test_input_matrix);

    milestones.segmentingTestInput({ attempt_number });

    const partial_matrices: Grid[] = separator.separate(test_input_matrix);

    milestones.testInputSeparated({ test_input_matrix, partial_matrices });

    const instances = await testSegmenter.segment({
      attempts: [...this.trainAttempts.rejected, ...this.testAttempts.rejected],
      train,
      partial_matrices,
    });

    milestones.testInputSegmented({ instances });

    attempt.dataset.input_matrix = test_input_matrix;
    attempt.dataset.instances = instances;

    const test_instances: TestInstance[] = [];

    for (const { input_instance_matrix } of instances) {
      const instance_name: string = this.names.next();

      const implementation: string = await encoder.encode({
        train,
        instance: { instance_name, input_instance_matrix },
        few_shot: false,
      });

      milestones.testImplementationGenerated({
        instance_name,
        input_instance_matrix,
        implementation,
      });
      milestones.instantiatingInstance({ instance_name });

      const input_value: ObjectState = await world.instantiate(
        canvas,
        train.class_declaration,
        implementation,
      );

      milestones.testInstanceEncoded({ instance_name, input_value });

      test_instances.push({
        instance_name,
        implementation,
        input_value,
        input_instance_matrix,
      });
    }

    return test_instances;
  }

  /** Renders every test object's output and composes them into the result. */
  private async composeOutput(
    train: LearnedTrainingSet,
    test_input_matrix: Grid,
    test_instances: TestInstance[],
  ): Promise<Grid> {
    const { milestones, renderer } = this.services;

    let result_matrix: Grid = blank(
      test_input_matrix.length,
      test_input_matrix[0].length,
    );
    const rendered: RenderedTestInstance[] = [];

    for (const instance of test_instances) {
      milestones.renderingOutput({
        phase: "prediction",
        instance_name: instance.instance_name,
        input_instance_matrix: instance.input_instance_matrix,
        output_value: instance.output_value,
      });

      const output_instance_matrix: Grid = await renderer.render({
        canvas: test_input_matrix,
        train,
        instance,
      });

      rendered.push(Object.assign(instance, { output_instance_matrix }));

      result_matrix = merge(result_matrix, output_instance_matrix);
    }

    milestones.testOutputComposed({ instances: rendered });

    return frame(result_matrix, train.output_canvas);
  }
}
