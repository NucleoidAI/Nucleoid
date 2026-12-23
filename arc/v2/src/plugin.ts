import { Model, Plugin, Rpc } from "@opencode/plugin";
import * as z from "zod";
import config from "../opencode.json" with { type: "json" };
import type { Ending, Report } from "./events.ts";
import { message } from "./message.ts";
import { load, skills, task } from "./skills.ts";
import { Steps } from "./steps.ts";
import { Toolbox, tools } from "./tools.ts";
import { messageOf, ProblemSchema, SolutionSchema } from "./types.ts";

const agent = "solver";
const title = "ARC";
export const timeout = 3_600_000;
const { steps: stepLimit } = config.agents[agent];

export const model = Model.Ref.parse(config.model);

export const arc = Rpc.define({
  id: "arc",
  methods: {
    solve: {
      input: ProblemSchema,
      output: SolutionSchema,
      errors: {
        solve_failed: z.object({
          error: z.string(),
          open: z.record(z.string(), z.unknown()),
        }),
      },
    },
  },
  events: {},
});

const SkillInput = z.object({ id: z.string() });

function wordingOf(error: { type: string; message: string }): string {
  return [error.type, error.message].filter(Boolean).join(": ");
}

export function arcPlugin(report: Report = () => undefined) {
  let toolbox: Toolbox | undefined;
  let requests = 0;
  return Plugin.define({
    id: "nuc.arc.v2",
    async setup(ctx) {
      await ctx.skill.transform((editor) => {
        for (const id of skills) editor.add(load(id));
      });
      await ctx.tool.transform((editor) => {
        for (const tool of tools(() => toolbox)) editor.add(tool);
      });
      await ctx.tool.hook("execute.after", (call) => {
        if (call.tool !== "skill" || call.status !== "completed") return;
        const input = SkillInput.safeParse(call.input);
        if (input.success)
          toolbox?.tell({ type: "skill", skill: input.data.id });
      });
      await ctx.session.hook("title", (request) => {
        request.result = title;
      });
      await ctx.session.hook("model.request", (request) => {
        delete request.headers["x-opencode-project"];
        requests += 1;
      });
      await ctx.permission.hook("evaluate", (evaluation) => {
        if (evaluation.effect === "ask") evaluation.effect = "deny";
      });

      async function watch(
        sessionID: string,
        box: Toolbox,
        signal: AbortSignal,
      ) {
        const names = new Map<string, string>();
        const events = ctx.event.subscribe({
          types: [
            "session.text.ended",
            "session.tool.input.started",
            "session.tool.failed",
            "session.retry.scheduled",
            "session.execution.failed",
          ],
          signal,
        });
        let failure: string | undefined;
        try {
          for await (const event of events) {
            if (event.data.sessionID !== sessionID) continue;
            if (event.type === "session.text.ended") {
              const text = event.data.text.trim();
              if (text !== "") box.tell({ type: "remark", text });
            } else if (event.type === "session.tool.input.started") {
              names.set(event.data.id, event.data.name);
            } else if (event.type === "session.tool.failed") {
              const tool = names.get(event.data.id) ?? "";
              const error = event.data.error.message;
              if (!box.ending) box.tell({ type: "tool_failed", tool, error });
            } else if (event.type === "session.retry.scheduled") {
              const { attempt, error } = event.data;
              box.tell({ type: "retry", attempt, error: wordingOf(error) });
            } else {
              failure = wordingOf(event.data.error);
            }
          }
        } catch (error) {
          if (!signal.aborted)
            box.end({ error: "report_failed", cause: error });
        }
        return failure;
      }

      await ctx.rpc.register(arc, {
        async solve(problem, { signal, error }) {
          const steps = new Steps(problem);
          const box = new Toolbox(steps, report);
          const watching = new AbortController();
          toolbox = box;
          requests = 0;
          try {
            const { id: sessionID } = await ctx.session.create({
              title,
              agent,
            });
            const failure = watch(sessionID, box, watching.signal);
            report({ type: "session" });
            await ctx.session.prompt({
              sessionID,
              text: message(problem),
              skills: [{ id: task }],
            });
            const idle = ctx.session.wait({ sessionID });
            const stop = AbortSignal.any([
              signal,
              AbortSignal.timeout(timeout),
            ]);
            const expired = new Promise<Ending>((resolve) => {
              const expire = () => resolve({ error: "timeout" });
              stop.addEventListener("abort", expire, { once: true });
            });
            const ending = await Promise.race([
              idle.then(() => undefined),
              box.ended,
              expired,
            ]);
            if (ending) {
              box.end(ending);
              await ctx.session.interrupt({ sessionID });
              await idle;
            }
            const { outcome, cost } = await ctx.session.get({ sessionID });
            watching.abort();
            const failed = await failure;
            const solution = steps.solution();
            const open = steps.open();
            const finished = solution && box.ending?.cause === undefined;
            const stopped: Ending | undefined =
              (finished ? undefined : box.ending) ??
              (solution
                ? undefined
                : failed !== undefined
                  ? { error: "session_failed", cause: failed }
                  : {
                      error:
                        requests >= stepLimit ? "step_limit" : "incomplete",
                    });
            report({
              type: "ended",
              outcome,
              requests,
              cost,
              error: stopped?.error,
              open,
            });
            if (!stopped && solution) return solution;
            const code = stopped?.error ?? "incomplete";
            const cause = stopped?.cause;
            return error(
              "solve_failed",
              [code, ...(cause === undefined ? [] : [messageOf(cause)])].join(
                ": ",
              ),
              { error: code, open },
            );
          } catch (cause) {
            const open = steps.open();
            report({
              type: "ended",
              requests,
              cost: 0,
              error: "plugin_failed",
              open,
            });
            return error("solve_failed", `plugin_failed: ${messageOf(cause)}`, {
              error: "plugin_failed",
              open,
            });
          } finally {
            watching.abort();
            toolbox = undefined;
          }
        },
      });
    },
  });
}

export default arcPlugin();
