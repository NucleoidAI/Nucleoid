import { requires } from "../../core/decorators/index.ts";
import { NucleoidError } from "../../core/errors.ts";
import { InvalidDataError } from "../../core/validation.ts";
import { blank, type Grid } from "../../domain/matrix.ts";
import type {
  ObjectState,
  TestInstance,
  TrainingInstance,
} from "../../domain/model.ts";
import { canvasOf, type World } from "../../nucleoid/world.ts";
import type { Display, Execution } from "../events.ts";
import {
  misdescribed,
  sameShape,
  unfaithful,
  type Finding,
  type Path,
} from "../findings.ts";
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

/** An object whose output state has no volume leaves the output: it is not drawn. */
function drawn(state: ObjectState | undefined): boolean {
  return state?.volume !== 0;
}

/**
 * The symbolic side of the work, in the three steps the solver's mindset
 * names: generalize a world model, figure out the objects it describes, and
 * apply its rules to them through Nucleoid.
 */
export class ModelingTools extends Toolset {
  constructor(
    progress: Progress,
    private readonly world: World,
  ) {
    super(progress);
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
    const { progress } = this;

    // Every run ends by listing the objects of the class `Object`.
    if (!/^\s*class\s+Object\b/.test(class_declaration)) {
      throw new Rejection("invalid_model", [
        { code: "class_not_object", path: ["class_declaration"] },
      ]);
    }

    // Without objects, the run only shows that Nucleoid takes the class and rules.
    await this.diagnosed([], () =>
      this.world.execute(
        canvasOf(progress.test.input_matrix),
        class_declaration,
        declarations,
        [],
      ),
    );

    progress.define({ class_declaration, declarations, output_canvas });

    return {
      result: { revision: progress.revision, remaining: progress.remaining() },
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
    const { progress } = this;
    const slot: Slot = progress.slot(scope, pair);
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
          ...sameShape(
            slot.output_matrix,
            draft.output_instance_matrix,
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

    const states: ObjectState[] = await this.encode(slot, drafts, [
      "instances",
    ]);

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
        remaining: progress.remaining(),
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
    const { progress } = this;
    const slots: readonly Slot[] =
      scope === "train" && pair === undefined
        ? progress.train
        : [progress.slot(scope, pair)];

    // Every slot runs before any takes its result: a refused call changes nothing.
    const runs: Run[] = [];
    for (const slot of slots) {
      runs.push(await this.run(slot));
    }
    const executions: Execution[] = runs.map((run: Run) => this.settle(run));

    return {
      result: {
        executions: executions.map(({ objects, findings, ...place }) => ({
          ...place,
          objects: objects.map((output_value: ObjectState) => ({
            instance_name: output_value.id,
            output_value,
            ...(scope === "test" ? { drawn: drawn(output_value) } : {}),
          })),
          checks: findings,
        })),
        remaining: progress.remaining(),
      },
      display: { kind: "executed", executions },
    };
  }

  /** Runs a Nucleoid step and turns its failure into a refusal that says where. */
  private async diagnosed<Result>(
    path: Path,
    step: () => Promise<Result>,
  ): Promise<Result> {
    try {
      return await step();
    } catch (error) {
      if (error instanceof NucleoidError) {
        throw new Rejection(
          "nucleoid_error",
          [{ code: "nucleoid_error", path }],
          {
            diagnostic: error.report.diagnostic ?? error.message,
            program: error.report.program,
          },
        );
      }
      if (error instanceof InvalidDataError) {
        throw new Rejection(
          error.code,
          error.issues.map(({ code, path: at }) => ({
            code,
            path: [...path, ...at],
          })),
        );
      }
      throw error;
    }
  }

  /**
   * Constructs each object on its own under the current class and returns
   * the states the implementations give them. Each object needs a name of
   * its own, and what its implementation says of its place and size must be
   * what its cells measure.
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
      const state: ObjectState = await this.diagnosed(
        [...at, "implementation"],
        () =>
          this.world.instantiate(
            canvasOf(slot.input_matrix),
            class_declaration,
            draft.implementation,
          ),
      );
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
    const { class_declaration, declarations } = progress.requireModel();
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

    const objects: ObjectState[] = await this.diagnosed(path, () =>
      this.world.execute(
        canvasOf(slot.input_matrix),
        class_declaration,
        declarations,
        instances.map(({ implementation }) => implementation),
      ),
    );

    // The rules give every object a state, and there is no object but these.
    const issues: Finding[] = [
      ...objects
        .filter(({ id }) =>
          instances.every(({ instance_name }) => instance_name !== id),
        )
        .map(({ id }): Finding => ({
          code: "unknown_object",
          path: [...path, id],
        })),
      ...instances.flatMap(({ instance_name }, index: number): Finding[] =>
        objects.some(({ id }) => id === instance_name)
          ? []
          : [{ code: "no_object", path: [...path, "instances", index] }],
      ),
    ];
    if (issues.length > 0) {
      throw new Rejection("invalid_object_states", issues);
    }

    return { slot, input_values, objects };
  }

  /** Gives a slot the states its run produced. */
  private settle({ slot, input_values, objects }: Run): Execution {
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
      return {
        scope: "train",
        pair: slot.pair,
        objects,
        findings: progress.findingsOf(slot),
      };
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
    return { scope: "test", objects, findings: progress.findingsOf(slot) };
  }
}
