import {
  type AgentEvent,
  type AgentUsage,
  type Conductor,
} from "./conductor/conductor.ts";
import { timed } from "./core/decorators/index.ts";
import { AgentError, messageOf } from "./core/errors.ts";
import type { Grammar } from "./data/grammar.ts";
import type {
  Example,
  ExampleLibrary,
  FewShotSettings,
} from "./data/library.ts";
import type { PuzzleSource } from "./data/puzzles.ts";
import { difference, type Grid } from "./domain/matrix.ts";
import type { Puzzle } from "./domain/model.ts";
import type { NucleoidRuntime } from "./nucleoid/runtime.ts";
import type { World } from "./nucleoid/world.ts";
import type { Journal, RunRecord } from "./reporting/journal.ts";
import type { Milestones, Stage } from "./reporting/milestones.ts";
import type { Display, WorkbenchEvent } from "./workbench/events.ts";
import { fewShot } from "./workbench/few-shot.ts";
import type { Prediction } from "./workbench/progress.ts";
import { WorkbenchServer } from "./workbench/server.ts";
import type { WorkbenchSettings } from "./workbench/settings.ts";
import { Workbench } from "./workbench/workbench.ts";

/** Everything a run works with, as the composition root builds it. */
export interface FlowServices {
  readonly puzzles: PuzzleSource;
  readonly runtime: NucleoidRuntime;
  readonly world: World;
  readonly library: ExampleLibrary;
  readonly grammar: Grammar;
  readonly conductor: Conductor;
  readonly milestones: Milestones;
  readonly journal: Journal;
}

/** What a run's configuration says beside the components it selects. */
export interface FlowSettings {
  readonly few_shot: FewShotSettings;
  readonly workbench: WorkbenchSettings;
}

function sum(total: AgentUsage | undefined, usage: AgentUsage): AgentUsage {
  return total
    ? {
        input: total.input + usage.input,
        output: total.output + usage.output,
        reasoning: total.reasoning + usage.reasoning,
        cache_read: total.cache_read + usage.cache_read,
        cache_write: total.cache_write + usage.cache_write,
        cost: total.cost + usage.cost,
      }
    : usage;
}

/** A finished run: its record and how many cells of the result are wrong. */
interface Solution {
  record: RunRecord;
  difference: number;
}

/**
 * One run on a puzzle. Where a static flow fixes the order of the steps,
 * this one hands the order to an agent: it opens a workbench on the puzzle,
 * lets the conductor's agent decide which operation comes next, and scores
 * the prediction the agent freezes.
 *
 * What stays with the program is what must not depend on the agent: the
 * expected test output, read only after the prediction is frozen, and the
 * display. Every milestone is called here, as the event it marks arrives;
 * the workbench and the conductor show nothing themselves.
 *
 * A flow serves one run.
 */
export class Flow {
  private workbench: Workbench | undefined;
  /** The examples the model has in its context from the start. */
  private examples: readonly Example[] = [];
  /** The agent harness's own names for its sessions, in order. */
  private readonly sessions: string[] = [];
  /** How many messages the agent has received. */
  private turns = 0;
  /** What the agent's harness has counted, once it has reported any. */
  private usage: AgentUsage | undefined;
  /** Settles when the agent has submitted its prediction. */
  private readonly submission = Promise.withResolvers<void>();
  /** The kind of work the agent is at, once its first call has shown it. */
  private stage: Stage | undefined;
  /** What stopped the run from within, if anything did. */
  private fault: { readonly error: unknown } | undefined;
  private readonly stop = new AbortController();

  constructor(
    private readonly services: FlowServices,
    private readonly settings: FlowSettings,
  ) {}

  /** Solves the puzzle and returns how many cells of the result are wrong. */
  async run(puzzle_id: string): Promise<number> {
    const { puzzles, journal } = this.services;
    const puzzle: Puzzle = await puzzles.load(puzzle_id);

    try {
      const solution: Solution = await this.solve(puzzle_id, puzzle);
      await journal.write(solution.record);
      return solution.difference;
    } catch (error) {
      // The trace of a failed run is what explains it. Its record never
      // holds the expected output, and a log that cannot be written must not
      // hide the failure itself.
      await journal
        .write(
          this.record(puzzle_id, puzzle.test.input, {
            error: messageOf(error),
          }),
        )
        .catch(() => undefined);
      throw error;
    }
  }

  @timed<Flow, Solution>((flow, duration, solution) => {
    flow.services.milestones.summary({
      difference: solution.difference,
      duration,
      calls: solution.record.calls.length,
      usage: flow.usage,
    });
  })
  private async solve(puzzle_id: string, puzzle: Puzzle): Promise<Solution> {
    const { milestones, runtime, conductor, world, library, grammar } =
      this.services;
    const test_input_matrix: Grid = puzzle.test.input;

    milestones.start({
      ...conductor.identity,
      version: await runtime.version(),
      puzzle_id,
      train: puzzle.train,
      test_input_matrix,
    });

    // The workbench gets the training pairs and the test input, and nothing else.
    const workbench = new Workbench(
      { puzzle_id, train: puzzle.train, test_input_matrix },
      { world, library, grammar },
      this.settings.workbench,
      (event: WorkbenchEvent) => {
        try {
          this.show(event);
        } catch (error) {
          this.fail(error);
        }
      },
    );
    this.workbench = workbench;

    const server = new WorkbenchServer(workbench, await this.brief());
    try {
      await conductor.conduct({
        puzzle_id,
        endpoint: await server.listen(),
        finished: () => workbench.prediction !== undefined,
        whenFinished: () => this.submission.promise,
        status: () => workbench.status(),
        observe: (event: AgentEvent) => {
          this.follow(event);
        },
        signal: this.stop.signal,
      });
    } catch (error) {
      // A run stopped from within failed for the reason it was stopped.
      throw this.fault ? this.fault.error : error;
    } finally {
      await server.close();
    }
    if (this.fault) {
      throw this.fault.error;
    }

    const prediction: Prediction | undefined = workbench.prediction;
    if (!prediction) {
      throw new AgentError("The agent finished without a prediction");
    }

    // The prediction is frozen; only now is the expected output read.
    const test_output_matrix: Grid = puzzle.test.output;
    const { result_matrix, overridden, findings } = prediction;

    milestones.comparison({ test_output_matrix, result_matrix });

    const cells: number = difference(result_matrix, test_output_matrix);
    return {
      record: this.record(puzzle_id, test_input_matrix, {
        overridden,
        checks: findings,
        test_output_matrix,
        result_matrix,
        difference: cells,
      }),
      difference: cells,
    };
  }

  /**
   * What the model knows before the agent's first call: the examples, unless
   * the agent is the one to ask for them.
   */
  private async brief(): Promise<string | undefined> {
    const { library, milestones } = this.services;
    if (this.settings.few_shot.delivery === "context") {
      this.examples = await library.examples();
    }
    if (this.examples.length === 0) {
      return undefined;
    }
    milestones.examplesGiven({ count: this.examples.length });
    return fewShot(this.examples);
  }

  private record(
    puzzle_id: string,
    test_input_matrix: Grid,
    outcome: RunRecord["outcome"],
  ): RunRecord {
    const { conductor } = this.services;
    return {
      puzzle_id,
      agent: {
        ...conductor.identity,
        sessions: this.sessions,
        turns: this.turns,
        usage: this.usage,
      },
      few_shot: {
        ...this.settings.few_shot,
        examples: this.examples.map(({ id }: Example) => id),
      },
      ...(this.workbench?.record() ?? {
        model: undefined,
        train: [],
        synthesized: [],
        test_instances: undefined,
      }),
      calls: this.workbench?.calls ?? [],
      test_input_matrix,
      outcome,
    };
  }

  /** Stops the run for a failure that is not the agent's. */
  private fail(error: unknown): void {
    this.fault ??= { error };
    this.stop.abort();
  }

  /** Opens a section when the agent turns to another kind of work. */
  private enter(stage: Stage): void {
    if (this.stage !== stage) {
      this.stage = stage;
      this.services.milestones.stage(stage);
    }
  }

  /**
   * Shows what the workbench reports: an input it separated as it opened, or
   * a tool call it carried out or refused.
   */
  private show(event: WorkbenchEvent): void {
    const { milestones } = this.services;

    if (event.type === "fault") {
      this.fail(event.error);
      return;
    }
    if (event.type === "separated") {
      // The workbench separates as it opens, before the agent's first call:
      // this belongs to no kind of the agent's work.
      milestones.inputsSeparated({
        inputs: event.inputs.map(({ scope, pair, matrix, components }) => ({
          scope,
          pair_number: pair,
          matrix,
          components,
        })),
      });
      return;
    }
    if (event.type === "refused") {
      const { error, repeated, issues, diagnostic } = event.refusal;
      this.enter(this.stage ?? "study");
      milestones.callRefused({
        tool: event.call.tool,
        error,
        repeated,
        issues,
        diagnostic,
      });
      return;
    }

    this.display(event.display);
    if (event.repeated) {
      milestones.callRepeated({ tool: event.call.tool });
    }
  }

  /** Shows what a call that was carried out gives the run to show. */
  private display(display: Display): void {
    const { milestones } = this.services;

    switch (display.kind) {
      case "puzzle_read":
        this.enter("study");
        milestones.puzzleRead();
        break;
      case "examples_listed":
        this.enter("study");
        milestones.examplesListed({ count: display.count });
        break;
      case "example_read":
        this.enter("study");
        milestones.exampleRead({ id: display.id, view: display.view });
        break;
      case "grammar_read":
        this.enter("study");
        milestones.grammarRead();
        break;
      case "status_read":
        this.enter(this.stage ?? "study");
        milestones.statusRead();
        break;
      case "components_separated":
        this.enter(display.scope === "train" ? "learning" : "prediction");
        milestones.componentsSeparated({
          scope: display.scope,
          pair_number: display.pair,
          side: display.side,
          matrix: display.matrix,
          components: display.components,
        });
        break;
      case "model_defined":
        this.enter("learning");
        milestones.modelDefined(display);
        break;
      case "training_instances_set":
        this.enter("learning");
        milestones.trainingInstancesSet({
          pair_number: display.pair,
          input_matrix: display.input_matrix,
          output_matrix: display.output_matrix,
          instances: display.instances,
          findings: display.findings,
        });
        break;
      case "test_instances_set":
        this.enter("prediction");
        milestones.testInstancesSet(display);
        break;
      case "executed": {
        // One call executes the test input, or training pairs: never both.
        const scope = display.executions.some(
          (execution) => execution.scope === "test",
        )
          ? "test"
          : "train";
        this.enter(scope === "train" ? "learning" : "prediction");
        milestones.executed({
          scope,
          pairs: display.executions.map((execution) => ({
            pair_number:
              execution.scope === "train" ? execution.pair : undefined,
            objects: execution.objects,
          })),
          findings: display.executions.flatMap(({ findings }) => findings),
        });
        break;
      }
      case "copies_synthesized":
        this.enter("learning");
        milestones.copiesSynthesized({
          pair_number: display.pair,
          variation: display.variation,
          routine: display.routine,
          source_matrix: display.source_matrix,
          input_matrix: display.input_matrix,
          copies: display.copies,
        });
        break;
      case "copies_executed":
        this.enter("learning");
        milestones.copiesExecuted({
          pair_number: display.pair,
          variation: display.variation,
          instances: display.instances,
          objects: display.objects,
        });
        this.settle(display);
        break;
      case "copy_rendered":
        this.enter("learning");
        milestones.copyRendered({
          pair_number: display.pair,
          variation: display.variation,
          instance_name: display.instance_name,
          input_instance_matrix: display.input_instance_matrix,
          output_value: display.output_value,
          output_instance_matrix: display.output_instance_matrix,
          findings: display.findings,
        });
        this.settle(display);
        break;
      case "output_rendered":
        this.enter("prediction");
        milestones.outputRendered(display);
        break;
      case "submitted":
        this.enter("prediction");
        milestones.submitted(display);
        this.submission.resolve();
        break;
    }
  }

  /**
   * Shows the synthesized pair a variation has come to, as soon as its last
   * copy has its drawing.
   */
  private settle({
    pair,
    variation,
    outcome,
  }: Extract<Display, { kind: "copies_executed" | "copy_rendered" }>): void {
    if (outcome.undrawn.length === 0) {
      this.services.milestones.pairSynthesized({
        pair_number: pair,
        variation,
        validated: outcome.validated,
        rejected: outcome.rejected,
        kept: outcome.kept,
      });
    }
  }

  /** Shows what the agent's harness reports, and counts what the agent uses. */
  private follow(event: AgentEvent): void {
    const { milestones } = this.services;

    switch (event.type) {
      case "awaiting":
        milestones.agentAwaited(event.endpoint);
        break;
      case "session":
        this.sessions.push(event.session);
        break;
      case "turn":
        this.turns = event.turn_number;
        milestones.agentTurn({ turn_number: event.turn_number });
        break;
      case "remark":
        milestones.agentRemark({ text: event.text });
        break;
      case "usage":
        this.usage = sum(this.usage, event.usage);
        milestones.usage(event.usage);
        break;
      case "tool_failed":
        milestones.agentToolFailed({ tool: event.tool, error: event.error });
        break;
      case "repeated":
        milestones.agentRepeated({
          tool: event.tool,
          times: event.times,
          refused: event.refused,
        });
        break;
      case "retrying":
        milestones.agentRetrying({
          attempt: event.attempt,
          error: event.error,
        });
        break;
      case "unfinished":
        milestones.agentUnfinished({ turn_number: event.turn_number });
        break;
    }
  }
}
