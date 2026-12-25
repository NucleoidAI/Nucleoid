import { requires } from "../../core/decorators/index.ts";
import { blank, type Grid } from "../../domain/matrix.ts";
import type {
  ObjectState,
  TestInstance,
  TrainingInstance,
  WorldModel,
} from "../../domain/model.ts";
import { drawn } from "../../domain/state.ts";
import { canvasOf, type Label, type World } from "../../nucleoid/world.ts";
import type { Attempt } from "../attempts.ts";
import type { Display, Execution, Kept, Observer } from "../events.ts";
import {
  comparedKinds,
  foreign,
  misdescribed,
  relabelling,
  replay,
  unfaithful,
  unplaced,
  type Finding,
  type Path,
} from "../findings.ts";
import type { Loop } from "../loop.ts";
import {
  apply,
  diagnosed,
  NucleoidRejection,
  relabelled,
} from "../nucleoid.ts";
import { pathOf, type Progress, type Slot } from "../progress.ts";
import { DefineInput, ExecuteInput, InstancesInput } from "../schema.ts";
import { Rejection, tool, type Answer } from "../tool.ts";
import { defined, open, Toolset } from "../toolset.ts";

/** An object as the agent hands it in: its cells and the statement that constructs it. */
interface Draft {
  readonly input_instance_matrix: Grid;
  readonly implementation: string;
}

/** The result of the rules for one slot, before the slot takes it. */
interface Run {
  readonly slot: Slot;
  /** The input states under the current class, when the objects were constructed again. */
  readonly input_values: readonly ObjectState[] | undefined;
  readonly objects: ObjectState[];
}

/**
 * The symbolic side of the work, in the three steps the solver's mindset
 * names: generalize a world model, figure out the objects it describes, and
 * apply its rules to them through Nucleoid.
 */
export class ModelingTools extends Toolset {
  constructor(
    progress: Progress,
    loop: Loop | undefined,
    private readonly world: World,
    private readonly observe: Observer,
  ) {
    super(progress, loop);
  }

  @tool({
    name: "define",
    description:
      "Sets the world model: the class `Object`, the declarative rules over its objects, and how the output is framed. Replaces the model before it.",
    input: DefineInput,
  })
  @requires(open)
  async define({
    class_declaration,
    declarations,
    output_canvas,
  }: DefineInput): Promise<Answer> {
    const { loop, progress } = this;
    const model: WorldModel = {
      class_declaration,
      declarations,
      output_canvas,
    };

    // Every run ends by listing the objects of the class `Object`.
    if (!/^\s*class\s+Object\b/.test(class_declaration)) {
      throw new Rejection("invalid_model", [
        { code: "class_not_object", path: ["class_declaration"] },
      ]);
    }
    loop?.requireAnotherModel(model);

    // Without objects, the run only shows that Nucleoid takes the class and rules.
    await diagnosed([], () =>
      this.world.execute(
        canvasOf(progress.test.input_matrix),
        class_declaration,
        declarations,
        [],
      ),
    );

    this.work.define(model);

    return {
      result: { revision: progress.revision, remaining: this.work.remaining() },
      display: {
        kind: "model_defined",
        revision: progress.revision,
        class_declaration,
        declarations,
        output_canvas,
      },
    };
  }

  @tool({
    name: "instances",
    description:
      "Sets the objects of one training pair or of the test input: each object's cells, as a matrix of the grid's size, and the statement that constructs it. Replaces the objects that scope had.",
    input: InstancesInput,
  })
  @requires(open)
  @requires(defined)
  async instances({
    scope,
    pair,
    instances: drafts,
  }: InstancesInput): Promise<Answer> {
    const { loop, progress } = this;
    const slot: Slot = progress.slot(scope, pair);
    loop?.requireDifferentInstances(slot, drafts);
    const outputs: Grid[] = [];

    const issues: Finding[] = drafts.flatMap((draft, index: number) => {
      const output: Path = ["instances", index, "output_instance_matrix"];
      const findings: Finding[] = unfaithful(
        slot.input_matrix,
        draft.input_instance_matrix,
        ["instances", index, "input_instance_matrix"],
      );
      if (draft.output_instance_matrix === undefined) {
        if (slot.scope === "train") {
          findings.push({ code: "required", path: output });
        }
      } else if (slot.scope === "train") {
        outputs.push(draft.output_instance_matrix);
        findings.push(
          ...foreign(
            slot.output_matrix,
            draft.output_instance_matrix,
            drafts
              .slice(index + 1)
              .flatMap(({ output_instance_matrix }) =>
                output_instance_matrix ? [output_instance_matrix] : [],
              ),
            output,
          ),
        );
      } else {
        // A test object's output is drawn later, where its output state puts it.
        findings.push({ code: "unexpected", path: output });
      }
      return findings;
    });
    if (issues.length > 0) {
      throw new Rejection("invalid_instances", issues);
    }

    const states: ObjectState[] = await this.attempted(slot, drafts, () =>
      this.encode(slot, drafts, ["instances"]),
    );

    slot.encodedAt = progress.revision;
    slot.executedAt = undefined;

    let display: Extract<
      Display,
      { kind: "training_instances_set" | "test_instances_set" }
    >;
    if (slot.scope === "train") {
      const instances: TrainingInstance[] = drafts.map(
        (draft, index: number) => ({
          instance_name: states[index].id,
          input_instance_matrix: draft.input_instance_matrix,
          output_instance_matrix: outputs[index],
          implementation: draft.implementation,
          input_value: states[index],
        }),
      );
      slot.instances = instances;
      // Its variations were copies of the objects it had.
      progress.unsynthesize(slot.pair);
      display = {
        kind: "training_instances_set",
        pair: slot.pair,
        input_matrix: slot.input_matrix,
        output_matrix: slot.output_matrix,
        instances,
        findings: progress.findingsOf(slot),
      };
    } else {
      const instances: TestInstance[] = drafts.map((draft, index: number) => ({
        instance_name: states[index].id,
        input_instance_matrix: draft.input_instance_matrix,
        implementation: draft.implementation,
        input_value: states[index],
      }));
      slot.instances = instances;
      display = {
        kind: "test_instances_set",
        input_matrix: slot.input_matrix,
        instances,
        findings: progress.findingsOf(slot),
      };
    }

    return {
      result: {
        scope,
        ...(slot.scope === "train" ? { pair: slot.pair } : {}),
        instances: states.map((input_value: ObjectState) => ({
          instance_name: input_value.id,
          input_value,
        })),
        checks: display.findings,
        remaining: this.work.remaining(),
      },
      display,
    };
  }

  @tool({
    name: "execute",
    description:
      "Runs the rules over the objects of one training pair, of every training pair, or of the test input, and returns each object's output state with the checks that are open.",
    input: ExecuteInput,
  })
  @requires(open)
  @requires(defined)
  async execute({ scope, pair }: ExecuteInput): Promise<Answer> {
    const { loop, progress } = this;
    const slots: readonly Slot[] =
      scope === "train" && pair === undefined
        ? progress.train
        : [progress.slot(scope, pair)];
    if (scope === "test") {
      loop?.requireSynthesized();
    }
    loop?.requireUntried(slots);

    // Every slot runs before any takes its result.
    const runs: Run[] = [];
    for (const slot of slots) {
      runs.push(
        await this.attempted(slot, slot.instances ?? [], () => this.run(slot)),
      );
    }
    for (const run of runs) {
      this.settle(run);
    }
    const executions: Execution[] = [];
    for (const run of runs) {
      executions.push(await this.checked(run));
    }
    const kept: Kept | undefined = loop?.conclude();

    return {
      result: {
        executions: executions.map((execution: Execution) => ({
          scope: execution.scope,
          ...(execution.scope === "train" ? { pair: execution.pair } : {}),
          objects: execution.objects.map((output_value: ObjectState) => ({
            instance_name: output_value.id,
            output_value,
            ...(scope === "test" ? { drawn: drawn(output_value) } : {}),
          })),
          checks: execution.findings,
        })),
        ...(kept ? { kept: kept.model } : {}),
        remaining: this.work.remaining(),
      },
      display: { kind: "executed", executions, kept },
    };
  }

  private async attempted<Result>(
    slot: Slot,
    instances: readonly Attempt[],
    step: () => Promise<Result>,
  ): Promise<Result> {
    const { loop } = this;
    try {
      return await step();
    } catch (error) {
      if (!loop || !(error instanceof NucleoidRejection)) {
        throw error;
      }
      loop.fail(slot, instances, "refused");
      throw loop.refusal(
        error.code,
        error.issues,
        error.detail,
        loop.failed(slot),
      );
    }
  }

  /**
   * Constructs each object on its own under the current class and returns
   * the states the implementations give them. Each object needs a name of
   * its own, and what its implementation says of its place, size and color
   * must be what its cells measure.
   */
  private async encode(
    slot: Slot,
    drafts: readonly Draft[],
    path: Path,
  ): Promise<ObjectState[]> {
    const { class_declaration } = this.progress.requireModel();
    const states: ObjectState[] = [];
    const issues: Finding[] = [];

    for (const [index, draft] of drafts.entries()) {
      const at: Path = [...path, index];
      const state: ObjectState = await diagnosed(
        [...at, "implementation"],
        () =>
          this.world.instantiate(
            canvasOf(slot.input_matrix),
            class_declaration,
            draft.implementation,
          ),
      );
      this.observe({
        type: "instantiated",
        path: [...pathOf(slot), "instances", index],
        implementation: draft.implementation,
        input_instance_matrix: draft.input_instance_matrix,
        input_value: state,
      });
      if (states.some(({ id }) => id === state.id)) {
        issues.push({
          code: "duplicate_instance_name",
          path: [...at, "implementation"],
          actual: state.id,
        });
      }
      issues.push(
        ...misdescribed(state, draft.input_instance_matrix, [
          ...at,
          "input_value",
        ]),
      );
      states.push(state);
    }

    if (issues.length > 0) {
      throw new Rejection("instance_mismatch", issues);
    }
    return states;
  }

  /** Lets the rules run over a slot's objects. The slot itself stays as it is. */
  private async run(slot: Slot): Promise<Run> {
    const { progress } = this;
    const path: Path = pathOf(slot);
    const model: WorldModel = progress.requireModel();
    const { instances } = slot;
    if (!instances) {
      throw new Rejection("instances_undefined", [
        { code: "instances_undefined", path },
      ]);
    }

    // The class may have changed since: construct every object again under it.
    const input_values: ObjectState[] | undefined =
      slot.encodedAt === progress.revision
        ? undefined
        : await this.encode(slot, instances, [...path, "instances"]);

    const objects: ObjectState[] = await apply(
      this.world,
      canvasOf(slot.input_matrix),
      model,
      instances,
      path,
    );

    this.observe({ type: "states", path, objects });
    const issues: Finding[] =
      this.loop && slot.scope === "test" ? unplaced(objects, path) : [];
    if (issues.length > 0) {
      throw new NucleoidRejection("invalid_object_states", issues);
    }
    return { slot, input_values, objects };
  }

  /** Gives a slot the states its run produced. */
  private settle({ slot, input_values, objects }: Run): void {
    const { progress } = this;
    const { input_matrix } = slot;

    for (const [index, instance] of (slot.instances ?? []).entries()) {
      const state: ObjectState | undefined = objects.find(
        ({ id }) => id === instance.instance_name,
      );
      if (input_values) {
        instance.input_value = input_values[index];
      }
      if (state) {
        instance.output_value = state;
      }
    }
    slot.encodedAt = progress.revision;
    slot.executedAt = progress.revision;

    if (slot.scope === "train") {
      slot.relabelling = [];
      return;
    }

    for (const instance of slot.instances ?? []) {
      // A drawing belongs to the output state it was drawn for. An object
      // that is not drawn needs none: its place in the output stays empty.
      if (drawn(instance.output_value)) {
        delete instance.output_instance_matrix;
      } else {
        instance.output_instance_matrix = blank(
          input_matrix.length,
          input_matrix[0].length,
        );
      }
    }
  }

  private async checked({ slot, objects }: Run): Promise<Execution> {
    const { loop, progress, world } = this;
    if (slot.scope === "test") {
      loop?.pass(slot, slot.instances ?? []);
      return { scope: "test", objects, findings: progress.findingsOf(slot) };
    }

    const model: WorldModel = progress.requireModel();
    const instances: readonly TrainingInstance[] = slot.instances ?? [];
    slot.relabelling = await relabelling(
      instances,
      [...comparedKinds(model.declarations), ...progress.kinds()],
      pathOf(slot),
      (label?: Label) =>
        relabelled(world, canvasOf(slot.input_matrix), model, instances, label),
    );
    if (loop) {
      if (replay(instances, pathOf(slot)).length > 0) {
        loop.fail(slot, instances, "mismatched");
      } else {
        loop.pass(slot, instances);
      }
    }
    return {
      scope: "train",
      pair: slot.pair,
      objects,
      findings: progress.findingsOf(slot),
      failed: loop?.failure(slot) ? loop.failed(slot) : undefined,
    };
  }
}
