import * as Matrix from "./lib/Matrix.ts";
import * as milestone from "./lib/milestone.ts";
import { exceptionOf, type RunLog } from "./lib/run-log.ts";
import type {
  Call,
  Display,
  Fault,
  Scope,
  Snapshot,
  SolverEvent,
} from "./events.ts";
import * as nucleoid from "./nucleoid.ts";
import type { Grid, Problem, Solution } from "./types.ts";
import type { Usage } from "./usage.ts";

const remarkLength = 400;

function refusalOf({ error, issues, diagnostic }: Fault): string[] {
  if (diagnostic !== undefined) return [error, diagnostic];
  const [issue] = issues;
  if (!issue) return [error];
  const code = issue.code === error ? [] : [issue.code];
  const path = issue.path.length > 0 ? [issue.path.join(".")] : [];
  return [error, ...code, ...path];
}

export class Flow {
  private section?: "learning" | number;
  private synthesizing = false;
  private snapshot: Snapshot;
  private readonly calls: object[] = [];
  private readonly attempts: object[] = [];
  private readonly skills: string[] = [];
  private readonly totals = {
    requests: 0,
    prompt_tokens: 0,
    completion_tokens: 0,
    cached_tokens: 0,
    cost: 0,
  };

  constructor(
    private readonly log: RunLog,
    private readonly problem: Problem,
  ) {
    this.snapshot = {
      train: {
        dataset: problem.train.map(({ input, output }) => ({
          input_matrix: input,
          output_matrix: output,
        })),
      },
      synthesized: [],
      tests: problem.test.map(({ input }) => ({
        test_input_matrix: input,
        test_instances: [],
      })),
    };
  }

  private fields(tests: readonly object[] = this.snapshot.tests) {
    const { train, synthesized } = this.snapshot;
    const { attempts, calls, skills, totals: usage } = this;
    const predictions = tests.length === 1 ? tests[0] : { tests };
    return {
      train,
      synthesized,
      attempts,
      calls,
      skills,
      usage,
      ...predictions,
    };
  }

  async preview(puzzle_id: string): Promise<void> {
    const { train, test } = this.problem;
    this.log.checkpoint("preview", this.fields());
    milestone.start({
      puzzle_id,
      version: await nucleoid.version(),
      train,
      test_inputs: test.map(({ input }) => input),
    });
    this.log.checkpoint("opencode");
  }

  readonly usage = (tokens?: Usage): void => {
    this.totals.requests += 1;
    if (!tokens) return;
    const cached_tokens = tokens.prompt_tokens_details?.cached_tokens;
    milestone.usage({ ...tokens, cached_tokens });
    this.totals.prompt_tokens += tokens.prompt_tokens;
    this.totals.completion_tokens += tokens.completion_tokens;
    this.totals.cached_tokens += cached_tokens ?? 0;
    this.log.event("usage", tokens, this.fields());
  };

  readonly report = (event: SolverEvent): void => {
    switch (event.type) {
      case "session":
        milestone.learning();
        this.section = "learning";
        this.log.checkpoint("session");
        break;
      case "skill":
        milestone.skill_loaded(event);
        this.skills.push(event.skill);
        this.log.event("skill", { skill: event.skill }, this.fields());
        break;
      case "remark": {
        const text = event.text.replace(/\s+/g, " ");
        const shown = text.slice(0, remarkLength);
        milestone.agent_remark({ text: shown === text ? text : `${shown}…` });
        this.log.event("remark", { text: event.text });
        break;
      }
      case "retry":
        milestone.model_retrying(event);
        this.log.event("retry", event);
        break;
      case "tool_failed":
        milestone.tool_failed(event);
        this.log.event("tool_failed", event);
        break;
      case "call":
        this.call(event);
        break;
      case "ended": {
        const { type, cost, ...session } = event;
        this.totals.cost = cost;
        this.log.event(type, session, { ...this.fields(), session });
        break;
      }
    }
  };

  private call({ tool, skill, outcome, fault, exception, ...call }: Call) {
    const number = this.calls.length + 1;
    this.calls.push({
      number,
      tool,
      arguments: call.arguments,
      outcome,
      error: fault,
      checks: call.checks,
    });
    if (fault) {
      this.attempts.push({
        call: number,
        tool,
        stage: skill,
        status: "REJECTED",
        error: fault,
        exception: exception === undefined ? undefined : exceptionOf(exception),
      });
    }
    this.snapshot = call.snapshot;
    if (outcome === "refused" && fault) {
      milestone.call_refused({ tool, detail: refusalOf(fault) });
    } else if (call.scope && call.display.length > 0) {
      this.enter(call.scope);
      for (const display of call.display) {
        this.show(display);
      }
      if (call.checks?.length) {
        milestone.open_checks({ checks: call.checks });
      }
    }
    const detail = { number, tool, outcome, error: fault?.error };
    this.log.event("call", detail, this.fields(), skill);
  }

  private enter({ stage, test_number }: Scope): void {
    if (stage !== "prediction") {
      if (this.section !== "learning") milestone.learning();
      this.section = "learning";
    } else if (test_number !== undefined && this.section !== test_number) {
      if (this.synthesizing) {
        const dataset = this.snapshot.synthesized;
        milestone.training_dataset_synthesized({ dataset });
        this.synthesizing = false;
      }
      milestone.prediction({ test_number, tests: this.problem.test.length });
      this.section = test_number;
    }
  }

  private show(display: Display): void {
    switch (display.kind) {
      case "declarations": {
        const { class_declaration, declarations, output_canvas } =
          display.rules;
        milestone.inducing_declarations();
        milestone.declarations_induced({
          declarations: [class_declaration, ...declarations],
          output_canvas,
        });
        break;
      }
      case "training_objects":
        milestone.segmenting_training_objects(display);
        milestone.training_objects_segmented(display);
        break;
      case "instance":
        if (display.phase === "train") {
          milestone.encoding_instance(display);
          milestone.instantiating_instance(display);
          milestone.instance_encoded(display);
        } else {
          milestone.test_implementation_generated(display);
          milestone.instantiating_instance(display);
          milestone.test_instance_encoded(display);
        }
        break;
      case "states":
        milestone.state(display);
        break;
      case "synthesis":
        if (!this.synthesizing) milestone.synthesizing_training_dataset();
        this.synthesizing = true;
        break;
      case "synthesis_failed":
        milestone.synthesis_failed(display);
        break;
      case "copy":
        if (display.outcome !== "failed" || display.rendered) {
          milestone.rendering_output({ phase: "learning", ...display });
        }
        if (display.outcome === "failed") {
          milestone.synthesized_instance_failed(display);
        } else if (display.outcome === "validated") {
          milestone.synthesized_instance_validated(display);
        } else {
          milestone.synthesized_instance_rejected(display);
        }
        break;
      case "synthesized_pair":
        milestone.synthesized_dataset_validated(display);
        break;
      case "groups":
        milestone.segmenting_test_input(display);
        milestone.test_input_separated(display);
        break;
      case "test_objects":
        milestone.test_input_segmented(display);
        break;
      case "drawing":
        milestone.rendering_output({
          phase: "prediction",
          ...display.instance,
        });
        break;
      case "prediction":
        milestone.test_output_composed(display);
        break;
    }
  }

  compare(solution: Solution, expected: readonly Grid[], start: number) {
    const comparisons = solution.test.map(({ output }, index) => ({
      test_output_matrix: expected[index],
      result_matrix: output,
    }));
    const difference = comparisons.reduce(
      (sum, { result_matrix, test_output_matrix }) =>
        sum + Matrix.difference(result_matrix, test_output_matrix),
      0,
    );
    milestone.comparison({ comparisons });
    milestone.summary({ difference, duration: performance.now() - start });
    const tests = this.snapshot.tests.map((entry, index) => ({
      ...entry,
      ...comparisons[index],
    }));
    this.log.complete({ ...this.fields(tests), difference });
    return difference;
  }
}
