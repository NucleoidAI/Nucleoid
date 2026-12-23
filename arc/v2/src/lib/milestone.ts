import { inspect } from "node:util";
import * as Matrix from "./Matrix.ts";
import * as terminal from "./terminal.ts";

function oriented(title: string, orientation: unknown): string {
  const direction: string | undefined = terminal.orientation(orientation);
  return direction ? `${title} · ${direction}` : title;
}

let pending: { instance_name: string; panels: terminal.Panel[] } | undefined;

export function start({ version, puzzle_id, train, test_inputs }) {
  pending = undefined;
  terminal.header({ version, puzzle_id });
  const [first, ...further] = test_inputs;
  terminal.puzzle({ train, testInput: first });
  for (const [index, test_input_matrix] of further.entries()) {
    terminal.grid(`Test input ${index + 2}`, test_input_matrix);
  }
}

export function learning() {
  terminal.section(
    1,
    "Learn",
    "Infer reusable objects and transformation rules",
  );
}

export function inducing_declarations() {
  terminal.step("Inducing declarations");
}

export function declarations_induced({ declarations, output_canvas }) {
  terminal.code(`Declarations · Output canvas ${output_canvas}`, declarations);
}

export function segmenting_training_objects({
  attempt_number,
  pair_number,
  input_matrix,
  output_matrix,
}) {
  terminal.step(`Segmenting training objects · Attempt ${attempt_number}`, {
    key: "segmenting_training_objects",
    loop: true,
  });
  terminal.panels(`Train ${pair_number}`, [
    [
      terminal.gridPanel("Input", input_matrix, {
        key: "training_pair_input",
        loop: true,
      }),
      terminal.gridPanel("Output", output_matrix, {
        key: "training_pair_output",
        loop: true,
      }),
    ],
  ]);
}

export function training_objects_segmented({ instances }) {
  terminal.panels(
    "",
    instances.map(({ input_instance_matrix, output_instance_matrix }) => [
      terminal.gridPanel("Input", input_instance_matrix, {
        key: "training_input",
        loop: true,
      }),
      terminal.gridPanel("Output", output_instance_matrix, {
        key: "training_output",
        loop: true,
      }),
    ]),
  );
}

export function synthesizing_training_dataset() {
  terminal.step("Synthesizing training pairs");
}

function synthesized_panels(
  key: string,
  { input_instance_matrix, output_instance_matrix, output_value },
): terminal.Panel[] {
  return [
    terminal.gridPanel("Input", input_instance_matrix, {
      key: `${key}_input`,
      loop: true,
    }),
    terminal.gridPanel("Output", output_instance_matrix, {
      key: `${key}_output`,
      loop: true,
    }),
    terminal.valuePanel(
      oriented("Output state", output_value?.orientation),
      output_value,
      { key: `${key}_output_state`, loop: true },
    ),
  ];
}

export function synthesized_instance_rejected({
  instance_name,
  input_instance_matrix,
  output_instance_matrix,
  output_value,
  output_measurement,
}) {
  const mismatches: string[] = Object.entries(output_measurement).flatMap(
    ([property, measured]) => {
      const state: unknown = output_value?.[property];
      return state === measured
        ? []
        : [`${property} ${inspect(state)} ≠ ${inspect(measured)}`];
    },
  );
  terminal.rejection(
    [
      `Rejected ${instance_name}`,
      "Output state ≠ Placed output",
      ...mismatches,
    ].join(" · "),
    { key: "synthesized_instance_rejected", loop: true },
  );
  terminal.panels(instance_name, [
    synthesized_panels("rejected", {
      input_instance_matrix,
      output_instance_matrix,
      output_value,
    }),
  ]);
}

export function synthesized_instance_failed({
  instance_name,
  input_instance_matrix,
  output_value,
  error,
}: {
  instance_name: string;
  input_instance_matrix: number[][];
  output_value?: Record<string, unknown>;
  error: string;
}) {
  terminal.alert(
    `Synthesis of ${instance_name} failed · ${error} · continuing`,
  );
  const state: terminal.Panel[] = output_value
    ? [
        terminal.valuePanel(
          oriented("Output state", output_value.orientation),
          output_value,
          { key: "failed_output_state", loop: true },
        ),
      ]
    : [];
  terminal.panels(instance_name, [
    [
      terminal.gridPanel("Input", input_instance_matrix, {
        key: "failed_input",
        loop: true,
      }),
      ...state,
    ],
  ]);
}

export function synthesis_failed({
  pair_number,
  error,
}: {
  pair_number: number;
  error: string;
}) {
  terminal.alert(
    `Synthesis from Train ${pair_number} failed · ${error} · continuing`,
  );
}

export function synthesized_instance_validated({
  pair_number,
  instance_name,
  input_instance_matrix,
  output_instance_matrix,
  output_value,
}) {
  terminal.panels(`Synthesized ${pair_number} · ${instance_name}`, [
    synthesized_panels("synthesized", {
      input_instance_matrix,
      output_instance_matrix,
      output_value,
    }),
  ]);
}

export function synthesized_dataset_validated({
  pair_number,
  input_matrix,
  output_matrix,
}) {
  terminal.panels(`Synthesized ${pair_number}`, [
    [
      terminal.gridPanel("Input", input_matrix, {
        key: "synthesized_pair_input",
        loop: true,
      }),
      terminal.gridPanel("Output", output_matrix, {
        key: "synthesized_pair_output",
        loop: true,
      }),
    ],
  ]);
}

export function training_dataset_synthesized({ dataset }) {
  const pairs: string = dataset.length === 1 ? "pair" : "pairs";
  terminal.step(`${dataset.length} training ${pairs} synthesized`);
}

export function encoding_instance({ instance_name }) {
  terminal.step(`Encoding ${instance_name}`, {
    key: "encoding_instance",
    loop: true,
  });
}

export function instantiating_instance({ instance_name }) {
  terminal.step(`Instantiating ${instance_name}`, {
    key: "instantiating_instance",
    loop: true,
  });
}

export function instance_encoded({
  instance_name,
  implementation,
  input_instance_matrix,
  output_instance_matrix,
  input_value,
}) {
  terminal.panels(instance_name, [
    [
      terminal.gridPanel("Input crop", Matrix.crop(input_instance_matrix), {
        key: "input_crop",
        loop: true,
      }),
      terminal.gridPanel("Output crop", Matrix.crop(output_instance_matrix), {
        key: "output_crop",
        loop: true,
      }),
      terminal.codePanel("Implementation", implementation, {
        key: "implementation",
        loop: true,
      }),
      terminal.valuePanel(
        oriented("Input state", input_value?.orientation),
        input_value,
        { key: "input_state", loop: true },
      ),
    ],
  ]);
}

export function state({
  phase,
  attempt_number,
  objects,
}: {
  phase: "learning" | "prediction";
  attempt_number: number;
  objects: Record<string, unknown>[];
}) {
  const properties = [
    ...new Set(objects.flatMap((instance) => Object.keys(instance))),
  ].filter((property: string) => property !== "id");
  const stage: string = phase === "learning" ? "Learning" : "Prediction";

  terminal.table(
    `${stage} · State · Attempt ${attempt_number}`,
    ["id", ...properties],
    objects,
    { key: "state" },
  );
}

export function prediction({
  test_number,
  tests,
}: {
  test_number: number;
  tests: number;
}) {
  const input: string =
    tests === 1 ? "the test input" : `test input ${test_number} of ${tests}`;
  terminal.section(
    1 + test_number,
    "Predict",
    `Apply the learned world model to ${input}`,
  );
}

export function segmenting_test_input({ attempt_number }) {
  terminal.step(`Segmenting the test input · Attempt ${attempt_number}`, {
    key: "segmenting_test_input",
  });
}

export function test_input_separated({ test_input_matrix, partial_matrices }) {
  terminal.grid("Test input", test_input_matrix);
  terminal.panels("", [
    partial_matrices.map((partial_matrix) =>
      terminal.gridPanel("Group", partial_matrix, {
        key: "test_input_group",
        loop: true,
      }),
    ),
  ]);
}

export function test_input_segmented({
  group_number,
  partial_matrix,
  instances,
}) {
  const objects: string = instances.length === 1 ? "object" : "objects";
  terminal.step(
    `${instances.length} ${objects} identified · Group ${group_number}`,
    { key: "test_input_segmented", loop: true },
  );
  terminal.panels("", [
    [
      terminal.gridPanel("Group", partial_matrix, {
        key: "segmented_group",
        loop: true,
      }),
      ...instances.map(({ input_instance_matrix }) =>
        terminal.gridPanel("Input", input_instance_matrix, {
          key: "test_input_object",
          loop: true,
        }),
      ),
    ],
  ]);
}

export function test_implementation_generated({
  instance_name,
  input_instance_matrix,
  implementation,
}) {
  pending = {
    instance_name,
    panels: [
      terminal.gridPanel("Input crop", Matrix.crop(input_instance_matrix), {
        key: "input_crop",
        loop: true,
      }),
      terminal.codePanel("Implementation", implementation, {
        key: "implementation",
        loop: true,
      }),
    ],
  };
}

function flush_pending() {
  if (pending) {
    terminal.panels(pending.instance_name, [pending.panels]);
    pending = undefined;
  }
}

export function test_instance_encoded({ instance_name, input_value }) {
  if (pending?.instance_name !== instance_name) {
    flush_pending();
  }
  const panels: terminal.Panel[] = pending?.panels ?? [];
  pending = undefined;
  terminal.panels(instance_name, [
    [
      ...panels,
      terminal.valuePanel(
        oriented("Input state", input_value?.orientation),
        input_value,
        { key: "input_state", loop: true },
      ),
    ],
  ]);
}

export function rendering_output({
  phase,
  instance_name,
  input_instance_matrix,
  output_value,
  output_instance_matrix,
}: {
  phase: "learning" | "prediction";
  instance_name: string;
  input_instance_matrix: number[][];
  output_value?: Record<string, unknown>;
  output_instance_matrix?: number[][];
}) {
  terminal.step(`Rendering the output object · ${instance_name}`, {
    key: "rendering_output",
    loop: true,
  });
  if (phase === "prediction") {
    terminal.panels(instance_name, [
      [
        terminal.gridPanel("Input", input_instance_matrix, {
          key: "rendering_input",
          loop: true,
        }),
        terminal.valuePanel(
          oriented("Output state", output_value?.orientation),
          output_value,
          { key: "rendering_output_state", loop: true },
        ),
        terminal.gridPanel("Output", output_instance_matrix, {
          key: "rendering_result",
          loop: true,
        }),
      ],
    ]);
  }
}

export function test_output_composed({ instances, output_matrix }) {
  const objects: string = instances.length === 1 ? "object" : "objects";
  terminal.step(`${instances.length} output ${objects} composed`, {
    key: "test_output_composed",
  });
  terminal.panels("", [
    [
      ...instances.map(({ output_instance_matrix, output_value }) =>
        terminal.gridPanel(
          oriented("Output", output_value?.orientation),
          output_instance_matrix,
          { key: "test_output_object", loop: true },
        ),
      ),
      terminal.gridPanel("Result", output_matrix, { key: "test_result" }),
    ],
  ]);
}

export function open_checks({ checks }) {
  const label = (text: string) => ({ [inspect.custom]: () => text });
  terminal.table(
    "Open checks",
    ["check", "at", "expected", "found"],
    checks.map(({ code, path, expected, actual }) => ({
      check: label(code),
      at: label(path.join(" › ")),
      expected,
      ...(actual === undefined ? {} : { found: actual }),
    })),
    { key: "open_checks", loop: true },
  );
}

export function skill_loaded({ skill }: { skill: string }) {
  terminal.step(`Loading the skill · ${skill}`, {
    key: "skill_loaded",
    loop: true,
  });
}

export function agent_remark({ text }: { text: string }) {
  terminal.step(`Agent · ${text}`, { key: "agent_remark", loop: true });
}

export function call_refused({
  tool,
  detail,
}: {
  tool: string;
  detail: string[];
}) {
  terminal.rejection([`Refused ${tool}`, ...detail].join(" · "), {
    key: "call_refused",
    loop: true,
  });
}

export function model_retrying({
  attempt,
  error,
}: {
  attempt: number;
  error: string;
}) {
  terminal.alert(`Model request failed · ${error} · attempt ${attempt}`);
}

export function tool_failed({ tool, error }: { tool: string; error: string }) {
  terminal.alert(`Tool call ${tool} failed · ${error}`);
}

export function comparison({ comparisons }) {
  const loop: boolean = comparisons.length > 1;
  terminal.section(
    2 + comparisons.length,
    "Compare",
    "Expected and predicted canvases",
  );
  for (const [index, pair] of comparisons.entries()) {
    terminal.panels(loop ? `Test ${index + 1}` : "", [
      [
        terminal.gridPanel("Expected", pair.test_output_matrix, {
          key: "Expected",
          loop,
        }),
        terminal.gridPanel("Result", pair.result_matrix, {
          key: "Result",
          loop,
        }),
      ],
    ]);
  }
}

export function summary({ difference, duration }) {
  terminal.summary(difference, duration);
}

export function usage({ prompt_tokens, completion_tokens, cached_tokens }) {
  terminal.usage({ prompt_tokens, completion_tokens, cached_tokens });
}

export function failure(error) {
  flush_pending();
  terminal.failure(error);
}
