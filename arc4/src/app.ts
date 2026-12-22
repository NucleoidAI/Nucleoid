import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { OpenCode } from "@opencode/sdk";
import * as z from "zod";
import config from "../opencode.json" with { type: "json" };
import { compare, preview, usage, type Trace } from "./flow.ts";
import { arc, arcPlugin, model } from "./plugin.ts";
import { GridSchema, PuzzleSchema } from "./types.ts";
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

export async function run(
  puzzle_id: string,
  puzzle: unknown,
  directory: string,
) {
  const problem = PuzzleSchema.parse(puzzle);
  const start = performance.now();
  await preview(puzzle_id, problem);
  let trace: Trace | undefined;
  const plugin = arcPlugin((data) => {
    trace = data;
  });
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
    fetch: completions(usage),
  });
  try {
    await ready(host, directory, plugin.id);
    const solution = await host.rpc(arc).solve(problem, {
      location: { directory },
      signal: AbortSignal.timeout(3_600_000),
    });
    const { test } = z
      .object({
        test: z.array(z.object({ output: GridSchema.optional() })),
      })
      .parse(puzzle);
    const difference = compare(solution, test, start);
    if (puzzle_id !== "-" && trace) {
      const logs = join(import.meta.dirname, "..", "logs");
      await mkdir(logs, { recursive: true });
      const { train, attempts, test_instances } = trace;
      const tests = solution.test.map(({ output }, index) => ({
        test_instances: test_instances[index],
        test_input_matrix: problem.test[index].input,
        test_output_matrix: test[index].output,
        result_matrix: output,
      }));
      const log = {
        puzzle_id,
        train,
        attempts,
        ...(tests.length === 1 ? tests[0] : { tests }),
        difference,
      };
      await writeFile(
        join(logs, `${puzzle_id}.log.json`),
        JSON.stringify(log, null, 2),
      );
    }
    return { solution, difference };
  } finally {
    await host.close();
  }
}
