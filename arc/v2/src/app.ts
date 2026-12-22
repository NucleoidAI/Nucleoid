import { OpenCode } from "@opencode/sdk";
import * as z from "zod";
import config from "../opencode.json" with { type: "json" };
import { Flow } from "./flow.ts";
import type { RunLog } from "./lib/run-log.ts";
import { arc, arcPlugin, model, timeout } from "./plugin.ts";
import { GridSchema, PuzzleSchema, type Problem } from "./types.ts";
import { completions } from "./usage.ts";

const startupTimeout = 30_000;
const grace = 60_000;

const ExpectedSchema = z.object({
  test: z.array(z.object({ output: GridSchema })),
});

const FailureSchema = z.object({
  type: z.literal("solve_failed"),
  message: z.string(),
  data: z.object({
    error: z.string(),
    open: z.record(z.string(), z.unknown()),
  }),
});

async function ready(host: OpenCode.Interface, directory: string, id: string) {
  const location = { directory };
  const signal = AbortSignal.timeout(startupTimeout);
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

async function predict(problem: Problem, directory: string, flow: Flow) {
  const plugin = arcPlugin(flow.report);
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
    fetch: completions(flow.usage),
  });
  try {
    await ready(host, directory, plugin.id);
    return await host.rpc(arc).solve(problem, {
      location: { directory },
      signal: AbortSignal.timeout(timeout + grace),
    });
  } catch (error) {
    const failure = FailureSchema.safeParse(error);
    if (!failure.success) throw error;
    const { message, data } = failure.data;
    const open = Object.entries(data.open).map(
      ([skill, targets]) => `${skill} ${JSON.stringify(targets)}`,
    );
    throw new Error(
      [
        message,
        ...(open.length > 0 ? [`still open: ${open.join(", ")}`] : []),
      ].join(" · "),
    );
  } finally {
    await host.close();
  }
}

export async function run(
  puzzle_id: string,
  puzzle: unknown,
  directory: string,
  log: RunLog,
): Promise<number> {
  const problem = PuzzleSchema.parse(puzzle);
  const flow = new Flow(log, problem);
  const start = performance.now();
  await flow.preview(puzzle_id);
  const solution = await predict(problem, directory, flow);
  const expected = ExpectedSchema.parse(puzzle).test.map(
    ({ output }) => output,
  );
  return flow.compare(solution, expected, start);
}
