import * as z from "zod";
import type {
  Answer,
  Call,
  Ending,
  Issue,
  Report,
  SolverEvent,
} from "./events.ts";
import { Refusal, type Carried, type Steps } from "./steps.ts";
import { CodeSchema, GridSchema } from "./types.ts";

const repeatLimit = 3;

const Pair = z
  .int()
  .min(1)
  .describe("The number of a training pair, counted from 1.");

const Test = z
  .int()
  .min(1)
  .describe("The number of a test input, counted from 1.");

const InduceInput = z.strictObject({
  class_declaration: CodeSchema.describe(
    "The Nucleoid declaration of the class `Object`.",
  ),
  declarations: z
    .array(CodeSchema)
    .describe(
      "The declarative rules over `$Object`, in order: one statement or one block each.",
    ),
  output_canvas: z
    .enum(["EXACT", "FIT"])
    .describe(
      "How the composed output is framed. The canvas starts as large as the input and grows where an object reaches past it: `EXACT` keeps it as it is, `FIT` crops it to what is drawn.",
    ),
});

const SegmentInput = z.strictObject({
  pair: Pair,
  instances: z
    .array(
      z.strictObject({
        input_instance_matrix: GridSchema.describe(
          "The object's cells in the input: a matrix of the input's size, `0` everywhere else.",
        ),
        output_instance_matrix: GridSchema.describe(
          "The object's cells in the output: a matrix of the output's size, `0` everywhere else, and all `0` when the object leaves the output.",
        ),
      }),
    )
    .describe("Every object of the training pair."),
});

const ImplementationInput = z.strictObject({
  instance_name: z
    .string()
    .min(1)
    .describe(
      "The name of a training object, a synthesized copy or a test object.",
    ),
  implementation: CodeSchema.describe(
    "One Nucleoid statement that constructs the object under its name: `<instance_name> is Object(...)`.",
  ),
});

const ExecuteInput = z
  .strictObject({
    pair: Pair.optional().describe(
      "The number of a training pair, counted from 1, to run the rules over its objects. Give either `pair` or `test`.",
    ),
    synthesized: z
      .boolean()
      .optional()
      .describe(
        "With `pair`: `true` runs the rules over the synthesized copies of that pair instead of its objects.",
      ),
    test: Test.optional().describe(
      "The number of a test input, counted from 1, to run the rules over its objects. Give either `pair` or `test`.",
    ),
  })
  .refine(
    ({ pair, synthesized, test }) =>
      (pair === undefined) !== (test === undefined) &&
      (pair !== undefined || !synthesized),
    { error: "pair_or_test" },
  );

const SynthesizeInput = z.strictObject({ pair: Pair });

const RenderInput = z.strictObject({
  instance_name: z
    .string()
    .min(1)
    .describe("The name of a test object or of a synthesized copy."),
  output_instance_matrix: GridSchema.describe(
    "The object's output cells. Only their shape and colors count: the drawing is cropped and placed at the `x` and `y` of the object's output state.",
  ),
});

const SeparateInput = z.strictObject({ test: Test });

const GroupInput = z.strictObject({
  test: Test,
  group: z
    .int()
    .min(1)
    .describe("The number of a group of that test input, counted from 1."),
  instances: z
    .array(
      z.strictObject({
        input_instance_matrix: GridSchema.describe(
          "The object's cells: a matrix of the test input's size, `0` everywhere else.",
        ),
      }),
    )
    .describe("Every object of the group."),
});

const ComposeInput = z.strictObject({
  test: Test,
  override: z
    .boolean()
    .optional()
    .describe("`true` composes the prediction although checks are open."),
});

interface Definition {
  readonly name: string;
  readonly skill: string;
  readonly description: string;
  readonly input: z.ZodType;
  readonly carry: (steps: Steps, input: unknown) => Carried | Promise<Carried>;
}

function issuesOf(error: z.ZodError): Issue[] {
  return error.issues.map((issue) => ({
    code: issue.code === "custom" ? issue.message : issue.code,
    path: issue.path.map((key) =>
      typeof key === "symbol" ? String(key) : key,
    ),
    expected: "expected" in issue ? issue.expected : undefined,
  }));
}

function define<Input>(definition: {
  name: string;
  skill: string;
  description: string;
  input: z.ZodType<Input>;
  carry: (steps: Steps, input: Input) => Carried | Promise<Carried>;
}): Definition {
  const { input, carry } = definition;
  return {
    ...definition,
    carry(steps, value) {
      const parsed = input.safeParse(value);
      if (parsed.success) return carry(steps, parsed.data);
      const issues = issuesOf(parsed.error);
      throw new Refusal({ error: "invalid_arguments", issues });
    },
  };
}

const definitions: readonly Definition[] = [
  define({
    name: "learning_induce",
    skill: "learning-induce",
    description:
      "Sets the world model of the puzzle: the class `Object`, the declarative rules over its objects, and how the output is framed. Nucleoid runs the class and the rules without objects first, and its diagnostic refuses the call. Replaces the model before it and clears every implementation, state and drawing.",
    input: InduceInput,
    carry: (steps, input) => steps.induce(input),
  }),
  define({
    name: "learning_segment",
    skill: "learning-segment",
    description:
      "Sets the objects of one training pair: each object's cells in the input and in the output, as matrices of the grids' sizes. Refuses a cell that the input does not have there. Names and measures each object, and `checks` names the nonzero input cells that no object has. Replaces the objects that pair had.",
    input: SegmentInput,
    carry: (steps, input) => steps.segment(input),
  }),
  define({
    name: "object_implementation",
    skill: "object-implementation",
    description:
      "Sets the statement that constructs one object, a training object, a synthesized copy or a test object, and runs it under the class. Answers with the object's input state.",
    input: ImplementationInput,
    carry: (steps, input) => steps.implement(input),
  }),
  define({
    name: "object_execute",
    skill: "object-execute",
    description:
      "Runs the rules of the world model over the objects of one training pair, over the synthesized copies of one training pair, or over the objects of one test input. Answers with each object's output state. For the objects of a training pair, `checks` compares it with their cells in the training output.",
    input: ExecuteInput,
    carry: (steps, input) => steps.execute(input),
  }),
  define({
    name: "augmentation_synthesize",
    skill: "augmentation-synthesize",
    description:
      "Makes a copy of each object of one training pair, moved one cell right and one cell down and turned a quarter turn clockwise, on one shared canvas. Names and measures each copy. Once for each training pair.",
    input: SynthesizeInput,
    carry: (steps, input) => steps.synthesize(input),
  }),
  define({
    name: "prediction_render",
    skill: "prediction-render",
    description:
      "Sets the output drawing of one test object or of one synthesized copy. The drawing is cropped and placed at the `x` and `y` of the object's output state. The placed drawing is checked against that state.",
    input: RenderInput,
    carry: (steps, input) => steps.render(input),
  }),
  define({
    name: "prediction_separate",
    skill: "prediction-separate",
    description:
      "Separates one test input into groups of nonzero cells that touch each other, diagonally too. Answers with each group as a matrix of the input's size.",
    input: SeparateInput,
    carry: (steps, input) => steps.separate(input),
  }),
  define({
    name: "prediction_segment",
    skill: "prediction-segment",
    description:
      "Sets the objects of one group of a test input: each object's cells, as a matrix of the input's size. Refuses a cell that the input does not have there. Names and measures each object, and `checks` names the nonzero cells of the group that no object has. Replaces the objects that group had.",
    input: GroupInput,
    carry: (steps, input) => steps.segmentGroup(input),
  }),
  define({
    name: "prediction_compose",
    skill: "prediction-compose",
    description:
      "Merges the drawings of one test input's objects in order, frames the result as the world model says, and keeps it as the prediction of that test input. Refused while checks are open, unless `override` is `true`. Once every test input has a prediction, all of them are frozen.",
    input: ComposeInput,
    carry: (steps, input) => steps.compose(input),
  }),
];

interface Offered {
  readonly "~standard": {
    readonly version: 1;
    readonly vendor: string;
    readonly validate: (value: unknown) => { value: unknown };
    readonly jsonSchema: {
      readonly input: () => Record<string, unknown>;
      readonly output: () => Record<string, unknown>;
    };
  };
}

function offered(schema: z.ZodType): Offered {
  const document = () => z.toJSONSchema(schema);
  return {
    "~standard": {
      version: 1,
      vendor: "nuc-arc",
      validate: (value) => ({ value }),
      jsonSchema: { input: document, output: document },
    },
  };
}

export class Toolbox {
  private queue: Promise<unknown> = Promise.resolve();
  private refused = "";
  private repeats = 0;
  private readonly settled = Promise.withResolvers<Ending>();
  ending?: Ending;

  constructor(
    private readonly steps: Steps,
    private readonly report: Report,
  ) {}

  get ended(): Promise<Ending> {
    return this.settled.promise;
  }

  end(ending: Ending): void {
    this.ending ??= ending;
    this.settled.resolve(this.ending);
  }

  tell(event: SolverEvent): void {
    try {
      this.report(event);
    } catch (error) {
      this.end({ error: "report_failed", cause: error });
    }
    const further =
      event.type === "skill" ||
      event.type === "tool_failed" ||
      (event.type === "call" && event.outcome === "refused");
    if (further && this.steps.solution()) {
      this.end({ error: "prediction_frozen" });
    }
  }

  call(definition: Definition, input: unknown): Promise<string> {
    const answer = this.queue.then(() => this.carry(definition, input));
    this.queue = answer;
    return answer;
  }

  private repeated(tool: string, input: unknown): void {
    const call = JSON.stringify([tool, input]);
    this.repeats = call === this.refused ? this.repeats + 1 : 1;
    this.refused = call;
    if (this.repeats >= repeatLimit) this.end({ error: "repeated_refusal" });
  }

  private async carry(
    { name, skill, carry }: Definition,
    input: unknown,
  ): Promise<string> {
    const { steps } = this;
    let answer: Answer;
    let result: Pick<
      Call,
      "outcome" | "fault" | "exception" | "scope" | "display" | "checks"
    >;
    try {
      if (this.ending) throw new Refusal({ error: "run_ended", issues: [] });
      if (steps.solution())
        throw new Refusal({ error: "prediction_frozen", issues: [] });
      const { failed, cause, scope, display, checks, ...carried } = await carry(
        steps,
        input,
      );
      answer = { ok: true, ...carried.result, checks, open: steps.open() };
      result = {
        outcome: failed ? "failed" : "ok",
        fault: failed,
        exception: cause,
        scope,
        display,
        checks,
      };
      this.refused = "";
    } catch (error) {
      if (error instanceof Refusal) {
        const { fault, scope } = error;
        answer = { ok: false, ...fault };
        result = { outcome: "refused", fault, scope, display: [] };
        steps.reject(scope);
        this.repeated(name, input);
      } else {
        const fault = { error: "execution_failed", issues: [] };
        answer = { ok: false, ...fault };
        result = { outcome: "failed", fault, exception: error, display: [] };
        this.end({ error: fault.error, cause: error });
      }
    }
    const snapshot = steps.snapshot();
    this.tell({
      type: "call",
      tool: name,
      skill,
      arguments: input,
      ...result,
      snapshot,
    });
    return JSON.stringify(answer);
  }
}

export function tools(current: () => Toolbox | undefined) {
  return definitions.map((definition) => ({
    name: definition.name,
    description: definition.description,
    input: offered(definition.input),
    options: { codemode: false },
    async execute(input: unknown) {
      const answer = await current()?.call(definition, input);
      const idle: Answer = { ok: false, error: "not_running", issues: [] };
      return { content: answer ?? JSON.stringify(idle) };
    },
  }));
}
