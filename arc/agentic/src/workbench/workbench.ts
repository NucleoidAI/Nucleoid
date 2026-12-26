import { hash } from "node:crypto";
import { recover, serialized } from "../core/decorators/index.ts";
import { NucleoidError } from "../core/errors.ts";
import { InvalidDataError } from "../core/validation.ts";
import type { Grammar } from "../data/grammar.ts";
import type { ExampleLibrary } from "../data/library.ts";
import type { RelatedExample } from "../data/search.ts";
import type { WorldModel } from "../domain/model.ts";
import type { World } from "../nucleoid/world.ts";
import type { Display, Observer, Refusal, ToolCall } from "./events.ts";
import { Loop } from "./loop.ts";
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
  readonly related: readonly RelatedExample[];
}

type Outcome =
  { result: Body; display: Display } | { result: Body; refusal: Refusal };

function refusal({
  code: error,
  issues,
  detail,
  failed,
  kept,
}: Rejection): Outcome {
  const { diagnostic, program } = detail;
  return {
    result: { ok: false, error, issues, ...detail },
    refusal: {
      error,
      issues,
      diagnostic: typeof diagnostic === "string" ? diagnostic : undefined,
      program: typeof program === "string" ? program : undefined,
      failed,
      kept,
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
  private progress: Progress;
  private loop: Loop | undefined;
  /** The tools the run offers the agent, by name, in their listed order. */
  private offered: ReadonlyMap<string, Tool>;
  private readonly trace: ToolCall[] = [];
  private readonly made = new Set<string>();
  private repeated = 0;

  constructor(
    private readonly task: Task,
    private readonly services: WorkbenchServices,
    private readonly settings: WorkbenchSettings,
    private readonly observe: Observer,
  ) {
    [this.progress, this.loop, this.offered] = this.open();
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

  get stuck(): boolean {
    const { repeats } = this.settings;
    return repeats !== null && this.repeated >= repeats;
  }

  /** The world model and the objects as they stand. */
  record(): WorkbenchRecord {
    return this.work.record();
  }

  /** The status document, as the agent would read it from the status tool. */
  status(): Body {
    return { ok: true, ...this.work.status() };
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
    this.count(call);
    this.observe(
      "display" in outcome
        ? { type: "accepted", call, display: outcome.display }
        : { type: "refused", call, refusal: outcome.refusal },
    );
    return call.result;
  }

  @serialized
  restart(): Promise<void> {
    [this.progress, this.loop, this.offered] = this.open();
    this.made.clear();
    this.repeated = 0;
    return Promise.resolve();
  }

  private get work(): Loop | Progress {
    return this.loop ?? this.progress;
  }

  private open(): [Progress, Loop | undefined, ReadonlyMap<string, Tool>] {
    const { task, settings, observe } = this;
    const { world, library, grammar, related } = this.services;
    const { routines, minimum } = settings.synthesis;
    const progress = new Progress(
      task,
      // Synthesis is open work only where the run offers its tool.
      settings.tools.includes("synthesize") ? routines.length : 0,
    );
    const loop: Loop | undefined = settings.loop
      ? new Loop(progress, {
          retries: settings.retries,
          instancesFirst: settings.instances_first,
          minimum,
        })
      : undefined;
    const tools = new Map<string, Tool>(
      [
        new StudyTools(progress, loop, { library, grammar, related }),
        new ModelingTools(progress, loop, world, observe),
        new SynthesisTools(progress, loop, world, routines, observe),
        new CompositionTools(progress, loop, settings.gate),
      ].flatMap((toolset) => [...toolsOf(toolset)]),
    );
    const offered = new Map(
      settings.tools.map((name: string): [string, Tool] => {
        const found: Tool | undefined = tools.get(name);
        if (!found) {
          throw new Error(`No tool set has a tool named "${name}"`);
        }
        return [name, found];
      }),
    );
    return [progress, loop, offered];
  }

  private count({ tool, arguments: args }: ToolCall): void {
    const made: string = hash(
      "sha1",
      JSON.stringify([tool, args, this.record(), this.work.remaining()]),
    );
    this.repeated = this.made.has(made) ? this.repeated + 1 : 0;
    this.made.add(made);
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
      return refusal(error);
    }
    if (error instanceof InvalidDataError) {
      return refusal(new Rejection(error.code, error.issues));
    }
    if (error instanceof NucleoidError) {
      return refusal(
        new Rejection("nucleoid_error", [], {
          diagnostic: error.report.diagnostic ?? error.message,
          program: error.report.program,
        }),
      );
    }
    // Anything else is a defect of the workbench, not of the call.
    this.observe({ type: "fault", error });
    return refusal(new Rejection("internal_error"));
  }
}
