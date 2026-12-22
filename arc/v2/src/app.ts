import { join } from "node:path";
import { OpenCode } from "@opencode/sdk";
import * as z from "zod";
import { PipelineLog } from "../../ref/src/lib/pipeline-log.ts";
import config from "../opencode.json" with { type: "json" };
import { compare, preview, usage, type Trace } from "./flow.ts";
import { arc, arcPlugin, model } from "./plugin.ts";
import { GridSchema, PuzzleSchema, type Problem } from "./types.ts";
import { completions } from "./usage.ts";

async function ready(host: OpenCode.Interface, directory: string, id: string) {
  const location = { directory };
  const signal = AbortSignal.timeout(30_000);
  const events = host.events.subscribe({
    types: ["plugin.updated", "provider.updated", "model.updated"],
    signal,
  });
  for await (const _event of events) {
    const plugins = await host.plugin.list({ location }, { signal });
    const plugin = plugins.data.find((entry) => entry.id === id);
    if (!plugin) continue;
    if (plugin.state.status === "failed") throw new Error(plugin.state.error);
    const models = await host.model.list({ location }, { signal });
    if (
      models.data.some(
        (entry) =>
          entry.providerID === model.providerID && entry.id === model.id,
      )
    ) {
      return;
    }
  }
  throw new Error(`OpenCode did not activate ${id} and ${config.model}`);
}

async function predict(problem: Problem, directory: string, log?: PipelineLog) {
  let trace: Trace | undefined;
  const plugin = arcPlugin((data) => {
    trace = data;
  }, log);
  const host = await OpenCode.create({
    plugins: [plugin],
    config: {
      directory,
      project: false,
      claude: false,
      content: JSON.stringify(config),
    },
    instructions: { claude: false },
    models: { fetch: false },
    fs: { filewatcher: false },
    fetch: completions((tokens) => {
      log?.event("usage", tokens ?? {});
      usage(tokens);
    }),
  });
  try {
    await ready(host, directory, plugin.id);
    const solution = await host.rpc(arc).solve(problem, {
      location: { directory },
      signal: AbortSignal.timeout(3_600_000),
    });
    return { solution, trace };
  } finally {
    await host.close();
  }
}

export async function run(
  puzzle_id: string,
  puzzle: unknown,
  directory: string,
  log = puzzle_id === "-"
    ? undefined
    : new PipelineLog("v2", puzzle_id, join(import.meta.dirname, "..", "logs")),
) {
  try {
    const problem = PuzzleSchema.parse(puzzle);
    log?.puzzle(
      {
        dataset: problem.train.map(({ input, output }) => ({
          input_matrix: input,
          output_matrix: output,
        })),
      },
      problem.test.map(({ input }) => input),
    );
    const start = performance.now();
    await preview(puzzle_id, problem);
    log?.checkpoint("opencode");
    const { solution, trace } = await predict(problem, directory, log);
    const { test } = z
      .object({
        test: z.array(z.object({ output: GridSchema.optional() })),
      })
      .parse(puzzle);
    const difference = compare(solution, test, start);
    if (log) {
      if (!trace) throw new Error("Missing ARC plugin trace");
      const { train, test_instances } = trace;
      const tests = solution.test.map(({ output }, index) => ({
        test_instances: test_instances[index],
        test_input_matrix: problem.test[index].input,
        test_output_matrix: test[index].output,
        result_matrix: output,
      }));
      log.complete({
        train,
        ...(tests.length === 1 ? tests[0] : { tests }),
        difference,
      });
    }
    return { solution, difference };
  } catch (error) {
    log?.fail(error);
    throw error;
  }
}
