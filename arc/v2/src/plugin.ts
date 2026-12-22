import { Model, Plugin, Rpc } from "@opencode/plugin";
import * as z from "zod";
import config from "../opencode.json" with { type: "json" };
import { solve, type Trace } from "./flow.ts";
import { messageOf, ProblemSchema, SolutionSchema } from "./types.ts";

export const model = Model.Ref.parse(config.model);

export const arc = Rpc.define({
  id: "arc4",
  methods: {
    solve: {
      input: ProblemSchema,
      output: SolutionSchema,
      errors: { solve_failed: z.null() },
    },
  },
  events: {},
});

export function arcPlugin(completed?: (trace: Trace) => void) {
  return Plugin.define({
    id: "nuc.arc4",
    async setup(ctx) {
      await ctx.rpc.register(arc, {
        async solve(problem, { signal, error }) {
          try {
            const result = await solve(problem, signal, async (prompt) => {
              signal.throwIfAborted();
              const { text } = await ctx.experimental.generate.text(
                { model, prompt },
                { signal },
              );
              return text;
            });
            completed?.(result.trace);
            return result.solution;
          } catch (cause) {
            return error("solve_failed", messageOf(cause), null);
          }
        },
      });
    },
  });
}

export default arcPlugin();
