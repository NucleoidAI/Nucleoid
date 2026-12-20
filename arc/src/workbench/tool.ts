import type * as z from "zod";
import type { Method, MethodContext } from "../core/decorators/method.ts";
import { issuesOf } from "../core/validation.ts";
import type { Display } from "./events.ts";
import type { Finding } from "./findings.ts";

/** The fields of a JSON document that goes to the agent. */
export type Body = Readonly<Record<string, unknown>>;

/** What an operation hands back: the result the agent reads, and what the run shows of it. */
export interface Answer {
  readonly result: Body;
  readonly display: Display;
}

/**
 * Refuses a tool call. The agent receives the code, the issues and the
 * detail as one JSON document; nothing of the workbench changes.
 */
export class Rejection extends Error {
  static {
    this.prototype.name = "Rejection";
  }

  constructor(
    readonly code: string,
    readonly issues: readonly Finding[] = [],
    readonly detail: Body = {},
  ) {
    super(code);
  }
}

/** A tool as the agent is offered it: a name, what it does, and its arguments. */
export interface ToolDefinition<Input = unknown> {
  readonly name: string;
  readonly description: string;
  readonly input: z.ZodType<Input>;
  /**
   * Whether the tool only reads. A call that reads leaves the work as it is by
   * its nature, so making it again says nothing about the agent.
   */
  readonly reads?: boolean;
}

/** A tool bound to the object that carries it out. */
export interface Tool extends ToolDefinition {
  /** Checks the arguments, then runs the operation. */
  run(input: unknown): Promise<Answer>;
}

const registered = new WeakMap<object, Map<string, Tool>>();

/**
 * Offers a method to the agent as a tool. The method receives the arguments
 * its schema accepts, with defaults filled in; arguments the schema refuses
 * never reach it. This decorator goes above a method's other decorators, so
 * the tool runs the method as they left it.
 *
 *     @tool({ name: "define", description: "...", input: DefineInput })
 *     @requires(open)
 *     async define(input: DefineInput): Promise<Answer> { ... }
 */
export function tool<Input>(definition: ToolDefinition<Input>) {
  return function <This extends object>(
    method: Method<This, [Input], Answer | Promise<Answer>>,
    context: MethodContext<This, [Input], Answer | Promise<Answer>>,
  ): void {
    context.addInitializer(function (this: This): void {
      let tools = registered.get(this);
      if (!tools) {
        tools = new Map<string, Tool>();
        registered.set(this, tools);
      }
      tools.set(definition.name, {
        ...definition,
        run: async (input: unknown): Promise<Answer> => {
          const parsed = definition.input.safeParse(input);
          if (!parsed.success) {
            throw new Rejection("invalid_arguments", issuesOf(parsed.error));
          }
          return method.call(this, parsed.data);
        },
      });
    });
  };
}

/** The tools an object offers, by name. */
export function toolsOf(owner: object): ReadonlyMap<string, Tool> {
  return registered.get(owner) ?? new Map<string, Tool>();
}
