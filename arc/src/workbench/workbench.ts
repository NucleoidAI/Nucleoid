import { createHash } from "node:crypto";
import { recover, serialized } from "../core/decorators/index.ts";
import { NucleoidError } from "../core/errors.ts";
import { InvalidDataError } from "../core/validation.ts";
import type { Grammar } from "../data/grammar.ts";
import type { ExampleLibrary } from "../data/library.ts";
import type { WorldModel } from "../domain/model.ts";
import type { World } from "../nucleoid/world.ts";
import type {
  Display,
  Observer,
  Refusal,
  SeparatedInput,
  ToolCall,
} from "./events.ts";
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
  | { result: Body; display: Display; repeated: boolean }
  | { result: Body; refusal: Refusal };

/**
 * Where the agent solves a puzzle. The workbench holds the puzzle, the world
 * model the agent generalizes, the objects it figures out and the variations
 * it synthesizes, and it runs them through Nucleoid; the agent decides which
 * operation comes next. Every operation takes JSON and answers with one JSON
 * document: `ok` with the result, or the error code and the issues of a
 * refused call. Either is marked `repeated` when the agent has made the call
 * before to no other end: refused in the same way, or leaving the same work.
 *
 * The workbench displays nothing. Each call is handed to the observer with
 * the data a milestone shows, and so is each input it separates as it opens.
 */
export class Workbench {
  private readonly progress: Progress;
  /** The tools the run offers the agent, by name, in their listed order. */
  private readonly offered: ReadonlyMap<string, Tool>;
  private readonly trace: ToolCall[] = [];
  /**
   * A fingerprint of each call that was refused or that changed the work:
   * the call, how it ended and the work it left.
   */
  private readonly outcomes = new Set<string>();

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
      settings.separation,
    );
    const tools = new Map<string, Tool>(
      [
        new StudyTools(progress, { library, grammar }),
        new ModelingTools(progress, world),
        new SynthesisTools(progress, world, routines),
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

    // What the workbench separates is there before the agent's first call.
    const inputs: SeparatedInput[] = [...progress.train, progress.test].flatMap(
      (slot): SeparatedInput[] =>
        slot.components
          ? [
              {
                scope: slot.scope,
                pair: slot.scope === "train" ? slot.pair : undefined,
                matrix: slot.input_matrix,
                components: slot.components,
              },
            ]
          : [],
    );
    if (inputs.length > 0) {
      observe({ type: "separated", inputs });
    }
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
    const startedAt: number = performance.now();
    const outcome: Outcome = await this.dispatch(name, args);
    const call: ToolCall = {
      number: this.trace.length + 1,
      tool: name,
      arguments: args,
      result: outcome.result,
      duration: performance.now() - startedAt,
    };
    this.trace.push(call);
    this.observe(
      "display" in outcome
        ? {
            type: "accepted",
            call,
            display: outcome.display,
            repeated: outcome.repeated,
          }
        : { type: "refused", call, refusal: outcome.refusal },
    );
    return call.result;
  }

  /** A refused call is an answer, not a failure: the agent reads why and goes on. */
  @recover<Workbench, [string, unknown], Outcome>(
    (workbench, error, name, args) =>
      workbench.refuse(name, args, workbench.rejection(error)),
  )
  private async dispatch(name: string, args: unknown): Promise<Outcome> {
    const offered: Tool | undefined = this.offered.get(name);
    if (!offered) {
      throw new Rejection("unknown_tool", [
        { code: "unknown_tool", path: [name] },
      ]);
    }
    const { result, display } = await offered.run(args);
    // A call that reads changes nothing by its nature, however often it is made.
    const repeated: boolean =
      offered.reads !== true && this.repeats([name, args, "ok"]);
    return {
      result: { ok: true, ...(repeated ? { repeated } : {}), ...result },
      display,
      repeated,
    };
  }

  /** Reads whatever stopped a call as the reason it is refused. */
  private rejection(error: unknown): Rejection {
    if (error instanceof Rejection) {
      return error;
    }
    if (error instanceof InvalidDataError) {
      return new Rejection(error.code, error.issues);
    }
    if (error instanceof NucleoidError) {
      return new Rejection("nucleoid_error", [], {
        diagnostic: error.report.diagnostic ?? error.message,
        program: error.report.program,
      });
    }
    // Anything else is a defect of the workbench, not of the call.
    this.observe({ type: "fault", error });
    return new Rejection("internal_error");
  }

  private refuse(
    name: string,
    args: unknown,
    { code, issues, detail }: Rejection,
  ): Outcome {
    const { diagnostic, program } = detail;
    const repeated: boolean = this.repeats([name, args, code, issues]);
    return {
      result: {
        ok: false,
        error: code,
        ...(repeated ? { repeated } : {}),
        issues,
        ...detail,
      },
      refusal: {
        error: code,
        repeated,
        issues,
        diagnostic: typeof diagnostic === "string" ? diagnostic : undefined,
        program: typeof program === "string" ? program : undefined,
      },
    };
  }

  /**
   * Whether the same call has ended the same way before, with the work as it
   * stands now: it met the same refusal, or it was carried out and left this
   * same work. A call made again after the work has changed is not repeated:
   * it may be refused several times on the way to being right. A call that is
   * carried out is repeated when the work comes back to where that call left
   * it before, however many other calls lie between.
   */
  private repeats(outcome: readonly unknown[]): boolean {
    const fingerprint: string = createHash("sha256")
      .update(JSON.stringify([...outcome, this.progress.record()]))
      .digest("hex");
    const repeated: boolean = this.outcomes.has(fingerprint);
    this.outcomes.add(fingerprint);
    return repeated;
  }
}
