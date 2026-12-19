import { inspect } from "node:util";
import { crop } from "../../domain/matrix.ts";
import {
  reporters,
  type Milestones,
  type SynthesisDisplay,
} from "../milestones.ts";
import { orientation } from "./grid.ts";
import type { Panel } from "./panels.ts";
import { Terminal } from "./terminal.ts";

type Parameter<Milestone extends keyof Milestones> = Parameters<
  Milestones[Milestone]
>[0];

function oriented(title: string, degrees: unknown): string {
  const direction: string | undefined = orientation(degrees);
  return direction ? `${title} · ${direction}` : title;
}

/** Shows each milestone on the terminal, grouped and side by side. */
@reporters.register("terminal")
export class TerminalMilestones implements Milestones {
  private readonly terminal = new Terminal();

  /**
   * A test object's input crop and implementation wait here for its input
   * state, so the three share one box.
   */
  private pending: { instance_name: string; panels: Panel[] } | undefined;

  start({
    version,
    puzzle_id,
    train,
    test_input_matrix,
  }: Parameter<"start">): void {
    this.pending = undefined;
    this.terminal.header({ version, puzzle_id });
    this.terminal.puzzle({ train, testInput: test_input_matrix });
  }

  learning(): void {
    this.terminal.section(
      1,
      "Learn",
      "Infer reusable objects and transformation rules",
    );
  }

  inducingDeclarations(): void {
    this.terminal.step("Inducing declarations");
  }

  declarationsInduced({
    declarations,
    output_canvas,
  }: Parameter<"declarationsInduced">): void {
    this.terminal.code(
      `Declarations · Output canvas ${output_canvas}`,
      declarations,
    );
  }

  segmentingTrainingObjects({
    attempt_number,
    pair_number,
    input_matrix,
    output_matrix,
  }: Parameter<"segmentingTrainingObjects">): void {
    this.terminal.step(
      `Segmenting training objects · Attempt ${attempt_number}`,
      { key: "segmenting_training_objects", loop: true },
    );
    this.terminal.panels(`Train ${pair_number}`, [
      [
        this.terminal.gridPanel("Input", input_matrix, {
          key: "training_pair_input",
          loop: true,
        }),
        this.terminal.gridPanel("Output", output_matrix, {
          key: "training_pair_output",
          loop: true,
        }),
      ],
    ]);
  }

  trainingObjectsSegmented({
    instances,
  }: Parameter<"trainingObjectsSegmented">): void {
    this.terminal.panels(
      "",
      instances.map(({ input_instance_matrix, output_instance_matrix }) => [
        this.terminal.gridPanel("Input", input_instance_matrix, {
          key: "training_input",
          loop: true,
        }),
        this.terminal.gridPanel("Output", output_instance_matrix, {
          key: "training_output",
          loop: true,
        }),
      ]),
    );
  }

  encodingInstance({ instance_name }: Parameter<"encodingInstance">): void {
    this.terminal.step(`Encoding ${instance_name}`, {
      key: "encoding_instance",
      loop: true,
    });
  }

  instantiatingInstance({
    instance_name,
  }: Parameter<"instantiatingInstance">): void {
    this.terminal.step(`Instantiating ${instance_name}`, {
      key: "instantiating_instance",
      loop: true,
    });
  }

  instanceEncoded({
    instance_name,
    implementation,
    input_instance_matrix,
    output_instance_matrix,
    input_value,
  }: Parameter<"instanceEncoded">): void {
    this.terminal.panels(instance_name, [
      [
        this.terminal.gridPanel("Input crop", crop(input_instance_matrix), {
          key: "input_crop",
          loop: true,
        }),
        this.terminal.gridPanel("Output crop", crop(output_instance_matrix), {
          key: "output_crop",
          loop: true,
        }),
        this.terminal.codePanel("Implementation", implementation, {
          key: "implementation",
          loop: true,
        }),
        this.terminal.valuePanel(
          oriented("Input state", input_value.orientation),
          input_value,
          { key: "input_state", loop: true },
        ),
      ],
    ]);
  }

  state({ phase, attempt_number, objects }: Parameter<"state">): void {
    const properties: string[] = [
      ...new Set(objects.flatMap((instance) => Object.keys(instance))),
    ].filter((property: string) => property !== "id");
    const stage: string = phase === "learning" ? "Learning" : "Prediction";

    this.terminal.table(
      `${stage} · State · Attempt ${attempt_number}`,
      ["id", ...properties],
      objects,
      { key: "state" },
    );
  }

  attemptFailed({
    phase,
    attempt_number,
    error,
  }: Parameter<"attemptFailed">): void {
    const attempt: string = phase === "learning" ? "Training" : "Test";
    this.terminal.alert(
      `${attempt} attempt ${attempt_number} failed · ${error} · retrying`,
    );
  }

  synthesizingTrainingDataset(): void {
    this.terminal.step("Synthesizing training pairs");
  }

  synthesizedInstanceValidated({
    pair_number,
    instance_name,
    input_instance_matrix,
    output_instance_matrix,
    output_value,
  }: Parameter<"synthesizedInstanceValidated">): void {
    this.terminal.panels(`Synthesized ${pair_number} · ${instance_name}`, [
      this.synthesizedPanels("synthesized", {
        input_instance_matrix,
        output_instance_matrix,
        output_value,
      }),
    ]);
  }

  synthesizedInstanceRejected({
    instance_name,
    input_instance_matrix,
    output_instance_matrix,
    output_value,
    output_measurement,
  }: Parameter<"synthesizedInstanceRejected">): void {
    const mismatches: string[] = Object.entries(output_measurement).flatMap(
      ([property, measured]) => {
        const state: unknown = output_value?.[property];
        return state === measured
          ? []
          : [`${property} ${inspect(state)} ≠ ${inspect(measured)}`];
      },
    );
    this.terminal.rejection(
      [
        `Rejected ${instance_name}`,
        "Output state ≠ Placed output",
        ...mismatches,
      ].join(" · "),
      { key: "synthesized_instance_rejected", loop: true },
    );
    this.terminal.panels(instance_name, [
      this.synthesizedPanels("rejected", {
        input_instance_matrix,
        output_instance_matrix,
        output_value,
      }),
    ]);
  }

  synthesizedInstanceFailed({
    instance_name,
    input_instance_matrix,
    output_value,
    error,
  }: Parameter<"synthesizedInstanceFailed">): void {
    this.terminal.alert(
      `Synthesis of ${instance_name} failed · ${error} · continuing`,
    );
    this.terminal.panels(instance_name, [
      [
        this.terminal.gridPanel("Input", input_instance_matrix, {
          key: "failed_input",
          loop: true,
        }),
        this.terminal.valuePanel(
          oriented("Output state", output_value?.orientation),
          output_value,
          { key: "failed_output_state", loop: true },
        ),
      ],
    ]);
  }

  synthesisFailed({ pair_number, error }: Parameter<"synthesisFailed">): void {
    this.terminal.alert(
      `Synthesis from Train ${pair_number} failed · ${error} · continuing`,
    );
  }

  synthesizedDatasetValidated({
    pair_number,
    input_matrix,
    output_matrix,
  }: Parameter<"synthesizedDatasetValidated">): void {
    this.terminal.panels(`Synthesized ${pair_number}`, [
      [
        this.terminal.gridPanel("Input", input_matrix, {
          key: "synthesized_pair_input",
          loop: true,
        }),
        this.terminal.gridPanel("Output", output_matrix, {
          key: "synthesized_pair_output",
          loop: true,
        }),
      ],
    ]);
  }

  trainingDatasetSynthesized({
    dataset,
  }: Parameter<"trainingDatasetSynthesized">): void {
    const pairs: string = dataset.length === 1 ? "pair" : "pairs";
    this.terminal.step(`${dataset.length} training ${pairs} synthesized`);
  }

  prediction(): void {
    this.terminal.section(
      2,
      "Predict",
      "Apply the learned world model to the test input",
    );
  }

  segmentingTestInput({
    attempt_number,
  }: Parameter<"segmentingTestInput">): void {
    this.terminal.step(
      `Segmenting the test input · Attempt ${attempt_number}`,
      { key: "segmenting_test_input" },
    );
  }

  testInputSeparated({
    test_input_matrix,
    partial_matrices,
  }: Parameter<"testInputSeparated">): void {
    this.terminal.grid("Test input", test_input_matrix);
    this.terminal.panels("", [
      partial_matrices.map((partial_matrix) =>
        this.terminal.gridPanel("Group", partial_matrix, {
          key: "test_input_group",
          loop: true,
        }),
      ),
    ]);
  }

  testInputSegmented({ instances }: Parameter<"testInputSegmented">): void {
    const objects: string = instances.length === 1 ? "object" : "objects";
    this.terminal.step(`${instances.length} ${objects} identified`, {
      key: "test_input_segmented",
    });
    this.terminal.panels("", [
      instances.map(({ input_instance_matrix }) =>
        this.terminal.gridPanel("Input", input_instance_matrix, {
          key: "test_input_object",
          loop: true,
        }),
      ),
    ]);
  }

  testImplementationGenerated({
    instance_name,
    input_instance_matrix,
    implementation,
  }: Parameter<"testImplementationGenerated">): void {
    this.pending = {
      instance_name,
      panels: [
        this.terminal.gridPanel("Input crop", crop(input_instance_matrix), {
          key: "input_crop",
          loop: true,
        }),
        this.terminal.codePanel("Implementation", implementation, {
          key: "implementation",
          loop: true,
        }),
      ],
    };
  }

  testInstanceEncoded({
    instance_name,
    input_value,
  }: Parameter<"testInstanceEncoded">): void {
    if (this.pending?.instance_name !== instance_name) {
      this.flushPending();
    }
    const panels: Panel[] = this.pending?.panels ?? [];
    this.pending = undefined;
    this.terminal.panels(instance_name, [
      [
        ...panels,
        this.terminal.valuePanel(
          oriented("Input state", input_value.orientation),
          input_value,
          { key: "input_state", loop: true },
        ),
      ],
    ]);
  }

  renderingOutput({
    phase,
    instance_name,
    input_instance_matrix,
    output_value,
  }: Parameter<"renderingOutput">): void {
    this.terminal.step(`Rendering the output object · ${instance_name}`, {
      key: "rendering_output",
      loop: true,
    });
    if (phase === "prediction") {
      this.terminal.panels(instance_name, [
        [
          this.terminal.gridPanel("Input", input_instance_matrix, {
            key: "rendering_input",
            loop: true,
          }),
          this.terminal.valuePanel(
            oriented("Output state", output_value?.orientation),
            output_value,
            { key: "rendering_output_state", loop: true },
          ),
        ],
      ]);
    }
  }

  testOutputComposed({ instances }: Parameter<"testOutputComposed">): void {
    const objects: string = instances.length === 1 ? "object" : "objects";
    this.terminal.step(`${instances.length} output ${objects} composed`);
    this.terminal.panels("", [
      instances.map(({ output_instance_matrix, output_value }) =>
        this.terminal.gridPanel(
          oriented("Output", output_value?.orientation),
          output_instance_matrix,
          { key: "test_output_object", loop: true },
        ),
      ),
    ]);
  }

  comparison({
    test_output_matrix,
    result_matrix,
  }: Parameter<"comparison">): void {
    this.terminal.section(3, "Compare", "Expected and predicted canvases");
    this.terminal.panels("", [
      [
        this.terminal.gridPanel("Expected", test_output_matrix),
        this.terminal.gridPanel("Result", result_matrix),
      ],
    ]);
  }

  summary({ difference, duration }: Parameter<"summary">): void {
    this.terminal.summary(difference, duration);
  }

  usage(usage: Parameter<"usage">): void {
    this.terminal.usage(usage);
  }

  promptCacheAlert({ cached_tokens }: Parameter<"promptCacheAlert">): void {
    this.terminal.alert(
      typeof cached_tokens === "number"
        ? `Provider prompt cache used · ${cached_tokens} cached input tokens`
        : "Provider prompt cache unverified · no cached token count reported",
    );
  }

  failure(error: unknown): void {
    this.flushPending();
    this.terminal.failure(error);
  }

  private synthesizedPanels(
    key: string,
    {
      input_instance_matrix,
      output_instance_matrix,
      output_value,
    }: Omit<SynthesisDisplay, "instance_name">,
  ): Panel[] {
    return [
      this.terminal.gridPanel("Input", input_instance_matrix, {
        key: `${key}_input`,
        loop: true,
      }),
      this.terminal.gridPanel("Output", output_instance_matrix, {
        key: `${key}_output`,
        loop: true,
      }),
      this.terminal.valuePanel(
        oriented("Output state", output_value?.orientation),
        output_value,
        { key: `${key}_output_state`, loop: true },
      ),
    ];
  }

  private flushPending(): void {
    if (this.pending) {
      this.terminal.panels(this.pending.instance_name, [this.pending.panels]);
      this.pending = undefined;
    }
  }
}
