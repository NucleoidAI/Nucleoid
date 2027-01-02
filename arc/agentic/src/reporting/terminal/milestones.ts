import { crop } from "../../domain/matrix.ts";
import type { Routine } from "../../domain/model.ts";
import type { Finding } from "../../workbench/findings.ts";
import { reporters, type Milestones, type Stage } from "../milestones.ts";
import { orientation } from "./grid.ts";
import type { Panel } from "./panels.ts";
import { Label, type TableRow } from "./table.ts";
import { Terminal } from "./terminal.ts";

type Parameter<Milestone extends keyof Milestones> = Parameters<
  Milestones[Milestone]
>[0];

const stages: Record<Stage, { title: string; detail: string }> = {
  search: {
    title: "Search",
    detail: "Find the solved puzzles most like this one",
  },
  study: {
    title: "Study",
    detail: "Read the puzzle, the examples and the grammar",
  },
  learning: {
    title: "Learn",
    detail: "Generalize the world model and figure out the training objects",
  },
  prediction: {
    title: "Predict",
    detail: "Apply the world model to the test input",
  },
};

/** How many lines of what the agent says are shown. */
const remarkLines = 12;

function oriented(title: string, degrees: unknown): string {
  const direction: string | undefined = orientation(degrees);
  return direction ? `${title} · ${direction}` : title;
}

function percent(probability: number): string {
  return `${Math.round(probability * 100)}%`;
}

function firstLine(text: string): string {
  return text.split("\n", 1)[0].trim();
}

function linesOf(text: string): string[] {
  return text
    .split("\n")
    .map((line: string) => line.trimEnd())
    .filter((line: string) => line !== "");
}

/** A variation's name: the training pair it is made from and, past the first, its number. */
function synthesized(pair_number: number, variation: number): string {
  const title = `Synthesized · Train ${pair_number}`;
  return variation === 1 ? title : `${title} · Variation ${variation}`;
}

/** What a routine does to every object, in words. */
function routineText({ x, y, rotation }: Routine): string {
  const moves: string[] = [
    ...(x === 0 ? [] : [`${Math.abs(x)} ${x > 0 ? "right" : "left"}`]),
    ...(y === 0 ? [] : [`${Math.abs(y)} ${y > 0 ? "down" : "up"}`]),
  ];
  const changes: string[] = [
    ...(moves.length > 0 ? [`moved ${moves.join(" and ")}`] : []),
    ...(rotation % 360 === 0 ? [] : [`turned ${rotation}°`]),
  ];
  return changes.length > 0 ? changes.join(", ") : "unchanged";
}

function findingRows(findings: readonly Finding[]): TableRow[] {
  return findings.map(({ code, path, expected, actual }) => ({
    check: new Label(code),
    at: new Label(path.join(" › ")),
    ...(expected === undefined ? {} : { expected }),
    ...(actual === undefined ? {} : { found: actual }),
  }));
}

/**
 * Shows each milestone on the terminal, grouped and side by side. The agent
 * decides the order of the work, so the terminal opens a new section each
 * time the agent turns to another kind of work, numbered as they come.
 */
@reporters.register("terminal")
export class TerminalMilestones implements Milestones {
  private readonly terminal = new Terminal();
  /** How many sections the run has opened. */
  private sections = 0;

  start({
    version,
    puzzle_id,
    conductor,
    agent,
    model,
    reasoning = false,
    train,
    test_input_matrix,
  }: Parameter<"start">): void {
    this.sections = 0;
    this.terminal.header({
      version,
      puzzle_id,
      agent: [
        conductor,
        agent,
        model,
        ...(reasoning ? ["reasoning"] : []),
      ].join(" · "),
    });
    this.terminal.puzzle({ train, testInput: test_input_matrix });
  }

  stage(stage: Stage): void {
    const { title, detail } = stages[stage];
    this.sections += 1;
    this.terminal.section(this.sections, title, detail);
  }

  examplesSearched({
    model,
    relevance,
    results,
    count,
  }: Parameter<"examplesSearched">): void {
    const datasets: string = count === 1 ? "dataset" : "datasets";
    this.terminal.step(
      [
        `Searching ${count} ${datasets}`,
        model,
        `relevance of ${percent(relevance)} and above`,
        ...(results === null ? [] : [`at most ${results}`]),
      ].join(" · "),
      { key: "examples_searched" },
    );
  }

  relatedFound({ related, usage }: Parameter<"relatedFound">): void {
    this.terminal.searchUsage(usage);
    this.terminal.table(
      "Related datasets",
      ["dataset", "closest", "relevance", "changes"],
      related.map(({ id, closest, relevance, changes }): TableRow => ({
        dataset: new Label(id),
        ...(closest === undefined
          ? {}
          : { closest: new Label(percent(closest)) }),
        relevance: new Label(percent(relevance)),
        changes: new Label(
          Object.entries(changes)
            .map(([change, count]) => `${change} ${count}`)
            .join(", "),
        ),
      })),
      { key: "related_found" },
    );
  }

  searchFailed({ error }: Parameter<"searchFailed">): void {
    this.terminal.alert(
      `Search failed · ${firstLine(error)} · continuing without it`,
    );
  }

  agentAwaited({ url, token }: Parameter<"agentAwaited">): void {
    this.terminal.note(`Waiting for an agent at ${url}`);
    this.terminal.note(`Authorization: Bearer ${token}`);
  }

  agentTurn({ turn_number }: Parameter<"agentTurn">): void {
    this.terminal.note(`Agent turn ${turn_number}`);
  }

  agentReasoning({ step, text }: Parameter<"agentReasoning">): void {
    if (step === 1) {
      this.terminal.note("Reasoning");
    }
    this.terminal.item(step, linesOf(text));
  }

  agentRemark({ text }: Parameter<"agentRemark">): void {
    const lines: string[] = linesOf(text);
    for (const line of lines.slice(0, remarkLines)) {
      this.terminal.note(`Agent  ${line}`);
    }
    if (lines.length > remarkLines) {
      this.terminal.note(`Agent  … ${lines.length - remarkLines} more lines`);
    }
  }

  agentUnfinished({ turn_number, stuck }: Parameter<"agentUnfinished">): void {
    this.terminal.alert(
      stuck
        ? `Agent turn ${turn_number} went round in circles · starting over`
        : `Agent turn ${turn_number} ended without a prediction · continuing`,
    );
  }

  agentRetrying({ attempt, error }: Parameter<"agentRetrying">): void {
    this.terminal.alert(
      `Model request failed · ${firstLine(error)} · attempt ${attempt}`,
    );
  }

  agentToolFailed({ tool, error }: Parameter<"agentToolFailed">): void {
    this.terminal.alert(`Tool call ${tool} failed · ${firstLine(error)}`);
  }

  usage(usage: Parameter<"usage">): void {
    this.terminal.usage(usage);
  }

  puzzleRead(): void {
    this.terminal.step("Reading the puzzle", {
      key: "puzzle_read",
      loop: true,
    });
  }

  examplesListed({ count }: Parameter<"examplesListed">): void {
    const examples: string = count === 1 ? "example" : "examples";
    this.terminal.step(`Listing the examples · ${count} ${examples}`, {
      key: "examples_listed",
      loop: true,
    });
  }

  exampleRead({ id, view }: Parameter<"exampleRead">): void {
    this.terminal.step(
      view === "model"
        ? `Reading the world model of example ${id}`
        : `Reading example ${id}`,
      { key: "example_read", loop: true },
    );
  }

  grammarRead(): void {
    this.terminal.step("Reading the grammar", {
      key: "grammar_read",
      loop: true,
    });
  }

  statusRead(): void {
    this.terminal.step("Reading the status", {
      key: "status_read",
      loop: true,
    });
  }

  componentsSeparated({
    scope,
    pair_number,
    side,
    matrix,
    components,
  }: Parameter<"componentsSeparated">): void {
    const grid: string =
      scope === "train" ? `Train ${pair_number} ${side}` : "Test input";
    const groups: string = components.length === 1 ? "component" : "components";
    this.terminal.step(`Separating ${grid} · ${components.length} ${groups}`, {
      key: "components_separated",
      loop: true,
    });
    this.terminal.panels(grid, [
      [
        this.terminal.gridPanel(side === "input" ? "Input" : "Output", matrix, {
          key: "components_grid",
          loop: true,
        }),
        ...components.map((component) =>
          this.terminal.gridPanel("Component", component, {
            key: "component",
            loop: true,
          }),
        ),
      ],
    ]);
  }

  modelDefined({
    revision,
    class_declaration,
    declarations,
    output_canvas,
  }: Parameter<"modelDefined">): void {
    this.terminal.code(
      `World model · Revision ${revision} · Output canvas ${output_canvas}`,
      [class_declaration, ...declarations],
      { key: "world_model", loop: true },
    );
  }

  trainingInstancesSet({
    pair_number,
    input_matrix,
    output_matrix,
    instances,
    findings,
  }: Parameter<"trainingInstancesSet">): void {
    const objects: string = instances.length === 1 ? "object" : "objects";
    this.terminal.step(
      `Figuring out Train ${pair_number} · ${instances.length} ${objects}`,
      { key: "training_instances", loop: true },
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
    for (const instance of instances) {
      this.terminal.panels(instance.instance_name, [
        [
          this.terminal.gridPanel(
            "Input crop",
            crop(instance.input_instance_matrix),
            { key: "input_crop", loop: true },
          ),
          this.terminal.gridPanel(
            "Output crop",
            crop(instance.output_instance_matrix),
            { key: "output_crop", loop: true },
          ),
          this.terminal.codePanel("Implementation", instance.implementation, {
            key: "implementation",
            loop: true,
          }),
          this.terminal.valuePanel(
            oriented("Input state", instance.input_value.orientation),
            instance.input_value,
            { key: "input_state", loop: true },
          ),
        ],
      ]);
    }
    this.checks(`Train ${pair_number}`, findings);
  }

  testInstancesSet({
    input_matrix,
    instances,
    findings,
  }: Parameter<"testInstancesSet">): void {
    const objects: string = instances.length === 1 ? "object" : "objects";
    this.terminal.step(
      `Figuring out the test input · ${instances.length} ${objects}`,
      { key: "test_instances", loop: true },
    );
    this.terminal.grid("Test input", input_matrix, {
      key: "test_input",
      loop: true,
    });
    for (const instance of instances) {
      this.terminal.panels(instance.instance_name, [
        [
          this.terminal.gridPanel(
            "Input crop",
            crop(instance.input_instance_matrix),
            { key: "input_crop", loop: true },
          ),
          this.terminal.codePanel("Implementation", instance.implementation, {
            key: "implementation",
            loop: true,
          }),
          this.terminal.valuePanel(
            oriented("Input state", instance.input_value.orientation),
            instance.input_value,
            { key: "input_state", loop: true },
          ),
        ],
      ]);
    }
    this.checks("Test", findings);
  }

  executed({ scope, pairs, findings }: Parameter<"executed">): void {
    const [only] = pairs;
    const place: string =
      scope === "test"
        ? "Test"
        : pairs.length === 1 && only.pair_number !== undefined
          ? `Train ${only.pair_number}`
          : "Train";
    const properties: string[] = [
      ...new Set(
        pairs.flatMap(({ objects }) =>
          objects.flatMap((instance) => Object.keys(instance)),
        ),
      ),
    ].filter((property: string) => property !== "id");
    // The objects of several pairs share one table, each row naming its pair.
    const several: boolean = pairs.length > 1;

    this.terminal.table(
      `${place} · Output states`,
      [...(several ? ["pair"] : []), "id", ...properties],
      pairs.flatMap(({ pair_number, objects }) =>
        objects.map((instance): TableRow =>
          several ? { pair: pair_number, ...instance } : instance,
        ),
      ),
      { key: "state", loop: true },
    );
    this.checks(place, findings);
  }

  instancesFailed({
    pair_number,
    tries_left,
  }: Parameter<"instancesFailed">): void {
    const place: string =
      pair_number === undefined ? "Test" : `Train ${pair_number}`;
    const sets: string = tries_left === 1 ? "set" : "sets";
    this.terminal.alert(
      tries_left === 0
        ? `${place} failed · no other instances left · needs a different declaration`
        : `${place} failed · ${tries_left} different ${sets} of instances left`,
    );
  }

  modelKept({ revision, from }: Parameter<"modelKept">): void {
    const model: string =
      from === revision
        ? `World model ${revision}`
        : `World model ${from}, now ${revision}`;
    this.terminal.alert(
      `Training still fails · no declaration left to try · continuing with ${model}`,
    );
  }

  copiesSynthesized({
    pair_number,
    variation,
    routine,
    source_matrix,
    input_matrix,
    copies,
  }: Parameter<"copiesSynthesized">): void {
    const objects: string = copies === 1 ? "copy" : "copies";
    this.terminal.step(
      `Synthesizing Train ${pair_number} · ${copies} ${objects} · ${routineText(routine)}`,
      { key: "copies_synthesized", loop: true },
    );
    this.terminal.panels(synthesized(pair_number, variation), [
      [
        this.terminal.gridPanel("Input", source_matrix, {
          key: "synthesis_source",
          loop: true,
        }),
        this.terminal.gridPanel("Synthesized input", input_matrix, {
          key: "synthesis_input",
          loop: true,
        }),
      ],
    ]);
  }

  copiesExecuted({
    pair_number,
    variation,
    instances,
    objects,
    findings,
  }: Parameter<"copiesExecuted">): void {
    const title: string = synthesized(pair_number, variation);
    const copies: string = instances.length === 1 ? "copy" : "copies";
    this.terminal.step(
      `Figuring out ${title} · ${instances.length} ${copies}`,
      { key: "copies_executed", loop: true },
    );
    for (const instance of instances) {
      this.terminal.panels(instance.instance_name, [
        [
          this.terminal.gridPanel(
            "Input crop",
            crop(instance.input_instance_matrix),
            { key: "input_crop", loop: true },
          ),
          this.terminal.codePanel(
            "Implementation",
            instance.implementation ?? "",
            { key: "implementation", loop: true },
          ),
          this.terminal.valuePanel(
            oriented("Input state", instance.input_value?.orientation),
            instance.input_value,
            { key: "input_state", loop: true },
          ),
        ],
      ]);
    }
    const properties: string[] = [
      ...new Set(objects.flatMap((instance) => Object.keys(instance))),
    ].filter((property: string) => property !== "id");
    this.terminal.table(
      `${title} · Output states`,
      ["id", ...properties],
      objects.map((instance): TableRow => instance),
      { key: "state", loop: true },
    );
    if (findings.length > 0) {
      this.rejected(title, findings);
    }
  }

  copyRendered({
    pair_number,
    variation,
    instance_name,
    input_instance_matrix,
    output_value,
    output_instance_matrix,
    findings,
  }: Parameter<"copyRendered">): void {
    this.terminal.step(`Rendering the output object · ${instance_name}`, {
      key: "rendering_output",
      loop: true,
    });
    this.terminal.panels(
      `${synthesized(pair_number, variation)} · ${instance_name}`,
      [
        [
          this.terminal.gridPanel("Input", input_instance_matrix, {
            key: "rendering_input",
            loop: true,
          }),
          this.terminal.valuePanel(
            oriented("Output state", output_value.orientation),
            output_value,
            { key: "rendering_output_state", loop: true },
          ),
          this.terminal.gridPanel("Output", output_instance_matrix, {
            key: "rendering_result",
            loop: true,
          }),
        ],
      ],
    );
    if (findings.length > 0) {
      this.rejected(instance_name, findings);
      this.terminal.alert(
        `Synthesized ${instance_name} rejected · its drawing is not what its output state asks for · continuing`,
      );
    }
  }

  pairSynthesized({
    pair_number,
    variation,
    validated,
    rejected,
    kept,
    skipped,
  }: Parameter<"pairSynthesized">): void {
    const title: string = synthesized(pair_number, variation);
    if (!kept) {
      this.terminal.alert(
        `${title} kept no copy · ${skipped ? "skipped" : "continuing"}`,
      );
      return;
    }
    this.terminal.panels(title, [
      [
        this.terminal.gridPanel("Input", kept.input_matrix, {
          key: "synthesized_input",
          loop: true,
        }),
        this.terminal.gridPanel("Output", kept.output_matrix, {
          key: "synthesized_output",
          loop: true,
        }),
      ],
    ]);
    const total: number = validated.length + rejected.length;
    const copies: string = total === 1 ? "copy" : "copies";
    this.terminal.step(
      `${title} · ${validated.length} of ${total} ${copies} validated`,
      { key: "pair_synthesized", loop: true },
    );
  }

  synthesisSkipped({
    pair_number,
    variation,
  }: Parameter<"synthesisSkipped">): void {
    this.terminal.alert(
      `${synthesized(pair_number, variation)} failed · skipped`,
    );
  }

  outputRendered({
    instance_name,
    input_instance_matrix,
    output_value,
    output_instance_matrix,
    findings,
  }: Parameter<"outputRendered">): void {
    this.terminal.step(`Rendering the output object · ${instance_name}`, {
      key: "rendering_output",
      loop: true,
    });
    this.terminal.panels(instance_name, [
      [
        this.terminal.gridPanel("Input", input_instance_matrix, {
          key: "rendering_input",
          loop: true,
        }),
        this.terminal.valuePanel(
          oriented("Output state", output_value.orientation),
          output_value,
          { key: "rendering_output_state", loop: true },
        ),
        this.terminal.gridPanel("Output", output_instance_matrix, {
          key: "rendering_result",
          loop: true,
        }),
      ],
    ]);
    this.checks(instance_name, findings);
  }

  submitted({ instances, overridden, findings }: Parameter<"submitted">): void {
    const drawings = instances.flatMap(
      ({ output_instance_matrix, output_value }) =>
        output_instance_matrix
          ? [{ output_instance_matrix, output_value }]
          : [],
    );
    const objects: string = drawings.length === 1 ? "object" : "objects";
    this.terminal.step(`Composing ${drawings.length} output ${objects}`, {
      key: "output_composed",
      loop: true,
    });
    const panels: Panel[] = drawings.map(
      ({ output_instance_matrix, output_value }) =>
        this.terminal.gridPanel(
          oriented("Output", output_value?.orientation),
          output_instance_matrix,
          { key: "test_output_object", loop: true },
        ),
    );
    this.terminal.panels("", [panels]);
    if (overridden) {
      this.terminal.alert("Submitted with open checks");
      this.checks("Submission", findings);
    }
  }

  callRefused({
    tool,
    error,
    issues,
    diagnostic,
  }: Parameter<"callRefused">): void {
    this.terminal.rejection(`Refused ${tool} · ${error}`, {
      key: "call_refused",
      loop: true,
    });
    if (diagnostic !== undefined) {
      this.terminal.code("Nucleoid", diagnostic, {
        key: "diagnostic",
        loop: true,
      });
    }
    if (issues.length > 0) {
      this.terminal.table(
        "Issues",
        ["check", "at", "expected", "found"],
        findingRows(issues),
        { key: "issues", loop: true },
      );
    }
  }

  comparison({
    test_output_matrix,
    result_matrix,
  }: Parameter<"comparison">): void {
    this.sections += 1;
    this.terminal.section(
      this.sections,
      "Compare",
      "Expected and predicted canvases",
    );
    this.terminal.panels("", [
      [
        this.terminal.gridPanel("Expected crop", crop(test_output_matrix)),
        this.terminal.gridPanel("Result crop", crop(result_matrix)),
      ],
    ]);
  }

  summary({ difference, duration, calls, usage }: Parameter<"summary">): void {
    const thought: string =
      usage && usage.reasoning > 0 ? ` / ${usage.reasoning} reasoning` : "";
    const cost: string =
      usage && usage.cost > 0 ? ` · $${usage.cost.toFixed(4)}` : "";
    this.terminal.summary(difference, duration, [
      `Tool calls  ${calls}`,
      // An agent whose harness counts nothing used an unknown amount, not none.
      ...(usage
        ? [
            `Tokens      ${usage.input} input / ${usage.output} output${thought}${cost}`,
          ]
        : []),
    ]);
  }

  failure(error: unknown): void {
    this.terminal.failure(error);
  }

  private rejected(title: string, findings: readonly Finding[]): void {
    this.terminal.table(
      `${title} · Rejected`,
      ["check", "at", "expected", "found"],
      findingRows(findings),
      { key: "copy_rejected", loop: true },
    );
  }

  /** The open checks of one step, as a table of their own under the step's results. */
  private checks(place: string, findings: readonly Finding[]): void {
    if (findings.length > 0) {
      this.terminal.table(
        `${place} · Open checks`,
        ["check", "at", "expected", "found"],
        findingRows(findings),
        { key: "open_checks", loop: true },
      );
    }
  }
}
