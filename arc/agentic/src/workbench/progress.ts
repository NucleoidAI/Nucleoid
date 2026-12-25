import { frame } from "../domain/canvas.ts";
import { blank, merge, type Grid } from "../domain/matrix.ts";
import type {
  ArcPair,
  Routine,
  SynthesizedInstance,
  TestInstance,
  TrainingInstance,
  WorldModel,
} from "../domain/model.ts";
import type { Canvas } from "../nucleoid/world.ts";
import {
  composition,
  misdrawn,
  replay,
  uncovered,
  unseen,
  type Finding,
  type Path,
} from "./findings.ts";
import { Rejection, type Body } from "./tool.ts";

/** What the agent is given to solve. */
export interface Task {
  readonly puzzle_id: string;
  readonly train: readonly ArcPair[];
  /**
   * The test input. The expected test output never enters the workbench: the
   * flow keeps it and reads it once the prediction is frozen.
   */
  readonly test_input_matrix: Grid;
}

/** The answer the agent committed to. */
export interface Prediction {
  readonly result_matrix: Grid;
  /** Whether the agent submitted although checks were open. */
  readonly overridden: boolean;
  /** The checks that were open at submission. */
  readonly findings: readonly Finding[];
}

/** What the workbench holds at the end of a run, as the run log keeps it. */
export interface WorkbenchRecord {
  model: WorldModel | undefined;
  train: {
    input_matrix: Grid;
    output_matrix: Grid;
    instances: TrainingInstance[] | undefined;
  }[];
  /**
   * The variations of training pairs the agent synthesized. A variation has
   * its `input_matrix` and `output_matrix` once it is kept: every copy drawn,
   * and at least one of them validated.
   */
  synthesized: {
    pair: number;
    variation: number;
    routine: Routine;
    skipped?: boolean;
    input_matrix?: Grid;
    output_matrix?: Grid;
    instances: (SynthesizedInstance & { validated: boolean })[];
  }[];
  test_instances: TestInstance[] | undefined;
}

/**
 * How far the objects of one grid have come. A revision marks which world
 * model a step was made under, so a step made under an earlier model reads
 * as not made.
 */
interface Steps {
  readonly input_matrix: Grid;
  /** The revision of the world model that gave the objects their input states. */
  encodedAt: number | undefined;
  /** The revision of the world model whose rules gave the objects their output states. */
  executedAt: number | undefined;
}

/** The objects of one training pair. */
export interface PairSlot extends Steps {
  readonly scope: "train";
  /** The pair's number, counted from 1. */
  readonly pair: number;
  readonly output_matrix: Grid;
  instances: TrainingInstance[] | undefined;
  relabelling: readonly Finding[];
}

/** The objects of the test input. */
export interface TestSlot extends Steps {
  readonly scope: "test";
  instances: TestInstance[] | undefined;
}

export type Slot = PairSlot | TestSlot;

/** Where a slot's findings point. */
export function pathOf(slot: Slot): Path {
  return slot.scope === "train" ? ["train", slot.pair] : ["test"];
}

/**
 * A variation of one training pair: copies of the pair's objects, each moved
 * and turned as a routine says. The agent works on it as on the test input,
 * and it stands beside the puzzle: it opens no check.
 */
export interface SynthesizedPair {
  /** The training pair the variation is made from, counted from 1. */
  readonly pair: number;
  /** The variation's number among the run's routines, counted from 1. */
  readonly variation: number;
  readonly routine: Routine;
  /** The canvas every copy lies on: the pair's input, grown to hold them all. */
  readonly canvas: Canvas;
  /** The copies, in the order of the pair's objects. */
  readonly instances: SynthesizedInstance[];
  /** The revision of the world model whose rules gave the copies their output states. */
  executedAt: number | undefined;
}

/** What a synthesized pair's drawings have come to. */
export interface SynthesisOutcome {
  /** The copies whose drawings agree with their output states. */
  readonly validated: string[];
  /** The copies whose drawings do not. */
  readonly rejected: string[];
  /** The copies that have an output state but no drawing yet. */
  readonly undrawn: string[];
  /**
   * The pair the validated copies make, merged as a training pair is, once
   * no copy waits for a drawing.
   */
  readonly kept: { input_matrix: Grid; output_matrix: Grid } | undefined;
}

export interface Snapshot {
  readonly model: WorldModel;
  readonly revision: number;
  readonly pairs: readonly {
    readonly instances: readonly TrainingInstance[];
    readonly relabelling: readonly Finding[];
  }[];
}

export interface Steering {
  remaining(): Body[];
  failedStatus(slot: Slot): Body;
  skipped(synthesized: SynthesizedPair): boolean;
}

/** Where what is said about a synthesized pair points. */
export function pathOfSynthesized({ pair, variation }: SynthesizedPair): Path {
  return ["synthesized", pair, variation];
}

/**
 * What the agent has built so far: the world model it generalized, and the
 * objects it figured out in each training pair and in the test input. The
 * tools change it; everything here is a question about it.
 */
export class Progress {
  readonly train: readonly PairSlot[];
  readonly test: TestSlot;
  private worldModel: WorldModel | undefined;
  private revisions = 0;
  private frozen: Prediction | undefined;
  private readonly variations: SynthesizedPair[] = [];

  /**
   * `routines` says how many variations of each training pair the agent may
   * synthesize: `0` where the run does not offer synthesis.
   */
  constructor(
    readonly task: Task,
    readonly routines = 0,
  ) {
    this.train = task.train.map(({ input, output }, index: number) => ({
      scope: "train",
      pair: index + 1,
      input_matrix: input,
      output_matrix: output,
      instances: undefined,
      relabelling: [],
      encodedAt: undefined,
      executedAt: undefined,
    }));
    this.test = {
      scope: "test",
      input_matrix: task.test_input_matrix,
      instances: undefined,
      encodedAt: undefined,
      executedAt: undefined,
    };
  }

  get model(): WorldModel | undefined {
    return this.worldModel;
  }

  /** How many world models the agent has defined; `0` before the first. */
  get revision(): number {
    return this.revisions;
  }

  /** The frozen prediction, once the agent has submitted. */
  get prediction(): Prediction | undefined {
    return this.frozen;
  }

  /** The world model, which the call at hand cannot do without. */
  requireModel(): WorldModel {
    if (!this.worldModel) {
      throw new Rejection("model_undefined", [
        { code: "required", path: ["define"] },
      ]);
    }
    return this.worldModel;
  }

  /** Replaces the world model. Every step made under the one before reads as not made. */
  define(model: WorldModel): void {
    this.worldModel = model;
    this.revisions += 1;
  }

  snapshot(): Snapshot | undefined {
    const { worldModel } = this;
    if (!worldModel || !this.train.every((slot) => this.executed(slot))) {
      return undefined;
    }
    return {
      model: worldModel,
      revision: this.revisions,
      pairs: this.train.map(({ instances = [], relabelling }) => ({
        instances: instances.map((instance) => ({ ...instance })),
        relabelling,
      })),
    };
  }

  restore({ model, pairs }: Snapshot): void {
    this.define(model);
    for (const [index, slot] of this.train.entries()) {
      const { instances, relabelling } = pairs[index];
      slot.instances = instances.map((instance) => ({ ...instance }));
      slot.relabelling = relabelling;
      slot.encodedAt = this.revisions;
      slot.executedAt = this.revisions;
      this.unsynthesize(slot.pair);
    }
  }

  freeze(prediction: Prediction): void {
    this.frozen = prediction;
  }

  /** Whether the rules of the current world model have run over the slot's objects. */
  executed(slot: Slot): boolean {
    return slot.instances !== undefined && slot.executedAt === this.revisions;
  }

  /** The slot a call names: a training pair by its number, or the test input. */
  slot(scope: "train" | "test", pair: number | undefined): Slot {
    if (scope === "test") {
      if (pair !== undefined) {
        throw new Rejection("invalid_arguments", [
          { code: "unexpected", path: ["pair"] },
        ]);
      }
      return this.test;
    }
    if (pair === undefined) {
      throw new Rejection("invalid_arguments", [
        { code: "required", path: ["pair"] },
      ]);
    }
    return this.pair(pair);
  }

  /** The training pair a call names by its number, counted from 1. */
  pair(pair: number): PairSlot {
    const slot: PairSlot | undefined = this.train.at(pair - 1);
    if (!slot) {
      throw new Rejection("unknown_pair", [
        {
          code: "unknown_pair",
          path: ["pair"],
          expected: { minimum: 1, maximum: this.train.length },
          actual: pair,
        },
      ]);
    }
    return slot;
  }

  /** The synthesized pairs, in the order they were made. */
  get synthesized(): readonly SynthesizedPair[] {
    return this.variations;
  }

  /** The variation of a training pair, if the agent has made it. */
  variation(pair: number, variation: number): SynthesizedPair | undefined {
    return this.variations.find(
      (synthesized) =>
        synthesized.pair === pair && synthesized.variation === variation,
    );
  }

  /** Keeps a synthesized pair in place of the one the same routine made of the same pair. */
  synthesize(synthesized: SynthesizedPair): void {
    const index: number = this.variations.findIndex(
      ({ pair, variation }) =>
        pair === synthesized.pair && variation === synthesized.variation,
    );
    if (index === -1) {
      this.variations.push(synthesized);
    } else {
      this.variations[index] = synthesized;
    }
  }

  /** Forgets the variations of a training pair whose objects are replaced. */
  unsynthesize(pair: number): void {
    for (let index = this.variations.length - 1; index >= 0; index -= 1) {
      if (this.variations[index].pair === pair) {
        this.variations.splice(index, 1);
      }
    }
  }

  /** Whether the rules of the current world model have run over the copies. */
  applied(synthesized: SynthesizedPair): boolean {
    return synthesized.executedAt === this.revisions;
  }

  /**
   * Where a copy's drawing departs from its output state, or from the figure
   * that the training objects show for such a state.
   */
  mismatches(
    synthesized: SynthesizedPair,
    instance: SynthesizedInstance,
  ): Finding[] {
    return misdrawn(instance, this.witnesses(), [
      ...pathOfSynthesized(synthesized),
      instance.instance_name,
    ]);
  }

  private witnesses(): TrainingInstance[] {
    return this.train.flatMap((slot: PairSlot) =>
      this.executed(slot)
        ? (slot.instances ?? []).filter(
            (instance: TrainingInstance) =>
              instance.output_value !== undefined &&
              replay([instance], []).length === 0,
          )
        : [],
    );
  }

  /**
   * What the drawings of a synthesized pair have come to under the current
   * world model. A copy whose drawing does not agree with its output state
   * is left out of the pair.
   */
  outcome(synthesized: SynthesizedPair): SynthesisOutcome {
    const { worldModel } = this;
    const validated: SynthesizedInstance[] = [];
    const rejected: string[] = [];
    const undrawn: string[] = [];

    if (worldModel && this.applied(synthesized)) {
      for (const instance of synthesized.instances) {
        if (instance.misplaced) {
          rejected.push(instance.instance_name);
        } else if (!instance.output_instance_matrix) {
          undrawn.push(instance.instance_name);
        } else if (this.mismatches(synthesized, instance).length > 0) {
          rejected.push(instance.instance_name);
        } else {
          validated.push(instance);
        }
      }
    }

    const { width, height } = synthesized.canvas;
    return {
      validated: validated.map(({ instance_name }) => instance_name),
      rejected,
      undrawn,
      kept:
        worldModel && undrawn.length === 0 && validated.length > 0
          ? {
              input_matrix: merge(
                blank(height, width),
                ...validated.map(
                  ({ input_instance_matrix }) => input_instance_matrix,
                ),
              ),
              output_matrix: frame(
                merge(
                  blank(height, width),
                  ...validated.flatMap(({ output_instance_matrix }) =>
                    output_instance_matrix ? [output_instance_matrix] : [],
                  ),
                ),
                worldModel.output_canvas,
              ),
            }
          : undefined,
    };
  }

  kinds(): string[] {
    return [
      ...new Set(
        this.train.flatMap(({ instances }) =>
          (instances ?? []).flatMap(({ input_value: { kind } }) =>
            typeof kind === "string" ? [kind] : [],
          ),
        ),
      ),
    ];
  }

  /** Every open check: where the work so far departs from the puzzle. */
  findings(): Finding[] {
    return this.slots().flatMap((slot: Slot) => this.findingsOf(slot));
  }

  /**
   * The open checks of one slot. Each is checked as soon as the step it
   * needs is made: coverage with the objects, a training pair's output with
   * the canvas, and states and drawings with the execution.
   */
  findingsOf(slot: Slot): Finding[] {
    const { worldModel } = this;
    if (!slot.instances) {
      return [];
    }
    const path: Path = pathOf(slot);
    const executed: boolean = this.executed(slot);
    const coverage: Finding[] = uncovered(
      slot.input_matrix,
      slot.instances.map(({ input_instance_matrix }) => input_instance_matrix),
      [...path, "input_matrix"],
    );

    if (slot.scope === "train") {
      return [
        ...coverage,
        ...(worldModel
          ? composition(
              slot.output_matrix,
              slot.instances,
              { output_canvas: worldModel.output_canvas, ...slot },
              path,
            )
          : []),
        ...(executed
          ? [...replay(slot.instances, path), ...slot.relabelling]
          : []),
      ];
    }
    const witnesses: TrainingInstance[] = executed ? this.witnesses() : [];
    return [
      ...coverage,
      ...(this.train.every(({ instances }) => instances !== undefined)
        ? unseen(slot.instances, this.kinds(), path)
        : []),
      ...(executed
        ? slot.instances.flatMap((instance: TestInstance) =>
            misdrawn(instance, witnesses, [...path, instance.instance_name]),
          )
        : []),
    ];
  }

  /** The test objects that have an output state but no drawing yet. */
  undrawn(): string[] {
    const { instances } = this.test;
    return instances && this.executed(this.test)
      ? instances
          .filter(({ output_instance_matrix }) => !output_instance_matrix)
          .map(({ instance_name }) => instance_name)
      : [];
  }

  /** The steps a submission still lacks. */
  missing(): Finding[] {
    return [
      ...this.slots().flatMap((slot: Slot): Finding[] => {
        if (!slot.instances) {
          return [{ code: "instances_undefined", path: pathOf(slot) }];
        }
        return this.executed(slot)
          ? []
          : [{ code: "not_executed", path: pathOf(slot) }];
      }),
      ...this.undrawn().map((instance_name: string): Finding => ({
        code: "not_rendered",
        path: ["test", instance_name],
      })),
    ];
  }

  /**
   * The operations that still have work, as data. It tells the agent what is
   * missing, not what to do next: the order is the agent's.
   */
  remaining(): Body[] {
    if (this.frozen) {
      return [];
    }
    if (!this.worldModel) {
      return [{ operation: "define" }];
    }
    const stale = (slot: Slot): boolean =>
      slot.instances !== undefined && !this.executed(slot);
    const pairsOf = (slots: readonly PairSlot[]): number[] =>
      slots.map(({ pair }) => pair);

    const unset: PairSlot[] = this.train.filter(({ instances }) => !instances);
    const unexecuted: PairSlot[] = this.train.filter(stale);
    const undrawn: string[] = this.undrawn();

    const steps: Body[] = [
      ...(unset.length > 0
        ? [{ operation: "instances", scope: "train", pairs: pairsOf(unset) }]
        : []),
      ...(unexecuted.length > 0
        ? [
            {
              operation: "execute",
              scope: "train",
              pairs: pairsOf(unexecuted),
            },
          ]
        : []),
      ...this.unsynthesized(),
      ...(!this.test.instances
        ? [{ operation: "instances", scope: "test" }]
        : []),
      ...(stale(this.test) ? [{ operation: "execute", scope: "test" }] : []),
      ...(undrawn.length > 0
        ? [{ operation: "render", instances: undrawn }]
        : []),
    ];
    // A submission waits for every step but the optional ones.
    return steps.some(({ optional }) => optional !== true)
      ? steps
      : [...steps, { operation: "submit" }];
  }

  /**
   * The synthesis that is still open, where the run offers it: the training
   * pairs whose rules have run but whose variation has not, and the copies
   * that wait for a drawing. A submission needs none of it.
   */
  private unsynthesized(): Body[] {
    const steps: Body[] = [];
    for (let variation = 1; variation <= this.routines; variation += 1) {
      const pairs: number[] = this.train
        .filter((slot: PairSlot) => {
          const synthesized = this.variation(slot.pair, variation);
          return (
            slot.instances !== undefined &&
            slot.instances.length > 0 &&
            this.executed(slot) &&
            !(synthesized && this.applied(synthesized))
          );
        })
        .map(({ pair }) => pair);
      if (pairs.length > 0) {
        steps.push({
          operation: "synthesize",
          variation,
          pairs,
          optional: true,
        });
      }
    }
    for (const synthesized of this.variations) {
      const { undrawn } = this.outcome(synthesized);
      if (undrawn.length > 0) {
        steps.push({
          operation: "render",
          pair: synthesized.pair,
          variation: synthesized.variation,
          instances: undrawn,
          optional: true,
        });
      }
    }
    return steps;
  }

  /** What is done, what remains and every open check, as the agent reads it. */
  status(steering?: Steering): Body {
    const { test, worldModel } = this;
    const executed: boolean = this.executed(test);

    return {
      puzzle_id: this.task.puzzle_id,
      frozen: this.frozen !== undefined,
      model: worldModel
        ? {
            revision: this.revisions,
            declarations: worldModel.declarations.length,
            output_canvas: worldModel.output_canvas,
          }
        : null,
      train: this.train.map((slot: PairSlot) => ({
        pair: slot.pair,
        instances: slot.instances?.length ?? null,
        executed: this.executed(slot),
        ...steering?.failedStatus(slot),
      })),
      test: {
        instances: test.instances?.length ?? null,
        executed,
        ...steering?.failedStatus(test),
        rendered: (test.instances ?? [])
          .filter(
            ({ output_instance_matrix }) =>
              executed && output_instance_matrix !== undefined,
          )
          .map(({ instance_name }) => instance_name),
      },
      ...(this.routines > 0
        ? {
            synthesized: this.variations.map((synthesized) => {
              const { validated, rejected } = this.outcome(synthesized);
              return {
                pair: synthesized.pair,
                variation: synthesized.variation,
                copies: synthesized.instances.length,
                executed: this.applied(synthesized),
                ...(steering ? { skipped: steering.skipped(synthesized) } : {}),
                validated,
                rejected,
              };
            }),
          }
        : {}),
      checks: this.findings(),
      remaining: (steering ?? this).remaining(),
    };
  }

  /** The world model and the objects as they stand, in the datasets' key order. */
  record(steering?: Steering): WorkbenchRecord {
    return {
      model: this.worldModel,
      train: this.train.map(({ input_matrix, output_matrix, instances }) => ({
        input_matrix,
        output_matrix,
        instances: instances?.map((instance) => ({
          instance_name: instance.instance_name,
          input_instance_matrix: instance.input_instance_matrix,
          output_instance_matrix: instance.output_instance_matrix,
          implementation: instance.implementation,
          input_value: instance.input_value,
          ...(instance.output_value
            ? { output_value: instance.output_value }
            : {}),
        })),
      })),
      synthesized: this.variations.map((synthesized) => {
        const { validated, kept } = this.outcome(synthesized);
        return {
          pair: synthesized.pair,
          variation: synthesized.variation,
          routine: synthesized.routine,
          ...(steering ? { skipped: steering.skipped(synthesized) } : {}),
          ...(kept ?? {}),
          instances: synthesized.instances.map((instance) => ({
            instance_name: instance.instance_name,
            source: instance.source,
            input_instance_matrix: instance.input_instance_matrix,
            ...(instance.output_instance_matrix
              ? { output_instance_matrix: instance.output_instance_matrix }
              : {}),
            ...(instance.implementation === undefined
              ? {}
              : { implementation: instance.implementation }),
            ...(instance.input_value
              ? { input_value: instance.input_value }
              : {}),
            ...(instance.output_value
              ? { output_value: instance.output_value }
              : {}),
            validated: validated.includes(instance.instance_name),
          })),
        };
      }),
      test_instances: this.test.instances?.map((instance) => ({
        instance_name: instance.instance_name,
        input_instance_matrix: instance.input_instance_matrix,
        ...(instance.output_instance_matrix
          ? { output_instance_matrix: instance.output_instance_matrix }
          : {}),
        implementation: instance.implementation,
        input_value: instance.input_value,
        ...(instance.output_value
          ? { output_value: instance.output_value }
          : {}),
      })),
    };
  }

  slots(): Slot[] {
    return [...this.train, this.test];
  }
}
