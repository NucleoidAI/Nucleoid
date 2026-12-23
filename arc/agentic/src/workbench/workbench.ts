import { recover, serialized } from "../core/decorators/index.ts";
import { NucleoidError } from "../core/errors.ts";
import { InvalidDataError } from "../core/validation.ts";
import type { Grammar } from "../data/grammar.ts";
import type { ExampleLibrary } from "../data/library.ts";
import type { WorldModel } from "../domain/model.ts";
import type { World } from "../nucleoid/world.ts";
import type { Display, Observer, Refusal, ToolCall } from "./events.ts";
import type { Finding } from "./findings.ts";
import {
  Progress,
  type Prediction,
  type Task,
  type WorkbenchRecord,
} from "./progress.ts";
import type { WorkbenchSettings } from "./settings.ts";
import {
  Rejection,
  toolsOf,
  type Body,
  type Tool,
  type ToolDefinition,
} from "./tool.ts";
import { CompositionTools } from "./tools/composition.ts";
import { ModelingTools } from "./tools/modeling.ts";
import { StudyTools } from "./tools/study.ts";
import { SynthesisTools } from "./tools/synthesis.ts";

export interface WorkbenchServices {
  readonly world: World;
  readonly library: ExampleLibrary;
  readonly grammar: Grammar;
}

type Outcome =
  { result: Body; display: Display } | { result: Body; refusal: Refusal };

function refusal(
  error: string,
  issues: readonly Finding[],
  detail: Body,
): Outcome {
  const { diagnostic, program } = detail;
  return {
    result: { ok: false, error, issues, ...detail },
    refusal: {
      error,
      issues,
      diagnostic: typeof diagnostic === "string" ? diagnostic : undefined,
      program: typeof program === "string" ? program : undefined,
    },
  };
}

/**
 * Where the agent solves a puzzle. The workbench holds the puzzle, the world
 * model the agent generalizes, the objects it figures out and the variations
 * it synthesizes, and it runs them through Nucleoid; the agent decides which
 * operation comes next. Every operation takes JSON and answers with one JSON
 * document: `ok` with the result, or the error code and the issues of a
 * refused call.
 *
 * The workbench displays nothing. Each call is handed to the observer with
 * the data a milestone shows.
 */
export class Workbench {
  private readonly progress: Progress;
  /** The tools the run offers the agent, by name, in their listed order. */
  private readonly offered: ReadonlyMap<string, Tool>;
  private readonly trace: ToolCall[] = [];

  constructor(
    task: Task,
    { world, library, grammar }: WorkbenchServices,
    settings: WorkbenchSettings,
    private readonly observe: Observer,
  ) {
    const { routines } = settings.synthesis;
    const progress = new Progress(
      task,
      // Synthesis is open work only where the run offers its tool.
      settings.tools.includes("synthesize") ? routines.length : 0,
    );
    const tools = new Map<string, Tool>(
      [
        new StudyTools(progress, { library, grammar }),
        new ModelingTools(progress, world, observe),
        new SynthesisTools(progress, world, routines, observe),
        new CompositionTools(progress, settings.gate),
      ].flatMap((toolset) => [...toolsOf(toolset)]),
    );

    this.progress = progress;
    this.offered = new Map(
      settings.tools.map((name: string): [string, Tool] => {
        const offered: Tool | undefined = tools.get(name);
        if (!offered) {
          throw new Error(`No tool set has a tool named "${name}"`);
        }
        return [name, offered];
      }),
    );
  }

  get tools(): readonly ToolDefinition[] {
    return [...this.offered.values()];
  }

  get model(): WorldModel | undefined {
    return this.progress.model;
  }

  /** The frozen prediction, once the agent has submitted. */
  get prediction(): Prediction | undefined {
    return this.progress.prediction;
  }

  /** Every call so far, in order. */
  get calls(): readonly ToolCall[] {
    return this.trace;
  }

  /** The world model and the objects as they stand. */
  record(): WorkbenchRecord {
    return this.progress.record();
  }

  /** The status document, as the agent would read it from the status tool. */
  status(): Body {
    return { ok: true, ...this.progress.status() };
  }

  /**
   * Carries out one tool call and returns the JSON document the agent reads.
   * An agent may send several calls at once; they run one at a time, in the
   * order they arrive, so each sees the state the one before it left.
   */
  @serialized
  async call(name: string, args: unknown): Promise<Body> {
    const number = this.trace.length + 1;
    this.observe({ type: "started", number, tool: name, arguments: args });
    const startedAt: number = performance.now();
    const outcome: Outcome = await this.dispatch(name, args);
    const call: ToolCall = {
      number,
      tool: name,
      arguments: args,
      result: outcome.result,
      duration: performance.now() - startedAt,
    };
    this.trace.push(call);
    this.observe(
      "display" in outcome
        ? { type: "accepted", call, display: outcome.display }
        : { type: "refused", call, refusal: outcome.refusal },
    );
    return call.result;
  }

  /** A refused call is an answer, not a failure: the agent reads why and goes on. */
  @recover<Workbench, [string, unknown], Outcome>((workbench, error) =>
    workbench.refuse(error),
  )
  private async dispatch(name: string, args: unknown): Promise<Outcome> {
    const offered: Tool | undefined = this.offered.get(name);
    if (!offered) {
      throw new Rejection("unknown_tool", [
        { code: "unknown_tool", path: [name] },
      ]);
    }
    const { result, display } = await offered.run(args);
    return { result: { ok: true, ...result }, display };
  }

  private refuse(error: unknown): Outcome {
    if (error instanceof Rejection) {
      return refusal(error.code, error.issues, error.detail);
    }
    if (error instanceof InvalidDataError) {
      return refusal(error.code, error.issues, {});
    }
    if (error instanceof NucleoidError) {
      return refusal("nucleoid_error", [], {
        diagnostic: error.report.diagnostic ?? error.message,
        program: error.report.program,
      });
    }
    // Anything else is a defect of the workbench, not of the call.
    this.observe({ type: "fault", error });
    return refusal("internal_error", [], {});
  }
}
