import type { Grid } from "../domain/matrix.ts";
import type {
  ArcPair,
  TestInstance,
  TrainingInstance,
  WorldModel,
} from "../domain/model.ts";
import {
  composition,
  misdrawn,
  replay,
  uncovered,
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

  constructor(readonly task: Task) {
    this.train = task.train.map(({ input, output }, index: number) => ({
      scope: "train",
      pair: index + 1,
      input_matrix: input,
      output_matrix: output,
      instances: undefined,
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
        ...(executed ? replay(slot.instances, path) : []),
      ];
    }
    return [
      ...coverage,
      ...(executed
        ? slot.instances.flatMap((instance: TestInstance) =>
            misdrawn(instance, [...path, instance.instance_name]),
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
      ...(!this.test.instances
        ? [{ operation: "instances", scope: "test" }]
        : []),
      ...(stale(this.test) ? [{ operation: "execute", scope: "test" }] : []),
      ...(undrawn.length > 0
        ? [{ operation: "render", instances: undrawn }]
        : []),
    ];
    return steps.length > 0 ? steps : [{ operation: "submit" }];
  }

  /** What is done, what remains and every open check, as the agent reads it. */
  status(): Body {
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
      })),
      test: {
        instances: test.instances?.length ?? null,
        executed,
        rendered: (test.instances ?? [])
          .filter(
            ({ output_instance_matrix }) =>
              executed && output_instance_matrix !== undefined,
          )
          .map(({ instance_name }) => instance_name),
      },
      checks: this.findings(),
      remaining: this.remaining(),
    };
  }

  /** The world model and the objects as they stand, in the datasets' key order. */
  record(): WorkbenchRecord {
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

  private slots(): Slot[] {
    return [...this.train, this.test];
  }
}
