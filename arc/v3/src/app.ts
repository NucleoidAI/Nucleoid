import { Model } from "@opencode/plugin";
import { OpenCode } from "@opencode/sdk";
import * as z from "zod";
import type { PipelineLog } from "../../ref/src/lib/pipeline-log.ts";
import { compare, preview, solve, usage } from "../../v2/src/flow.ts";
import type { Operation } from "../../v2/src/queries.ts";
import { GridSchema, PuzzleSchema, type Problem } from "../../v2/src/types.ts";
import { completions } from "../../v2/src/usage.ts";
import config from "../opencode.json" with { type: "json" };
import { plugin, skills } from "./skills.ts";

const model = Model.Ref.parse(config.model);

async function ready(host: OpenCode.Interface, directory: string) {
  const location = { directory };
  const signal = AbortSignal.timeout(30_000);
  const events = host.events.subscribe({
    types: ["plugin.updated", "provider.updated", "model.updated"],
    signal,
  });
  for await (const _event of events) {
    const plugins = await host.plugin.list({ location }, { signal });
    const entry = plugins.data.find(({ id }) => id === plugin.id);
    if (!entry) continue;
    if (entry.state.status === "failed") throw new Error(entry.state.error);
    const models = await host.model.list({ location }, { signal });
    if (
      models.data.some(
        ({ id, providerID }) =>
          providerID === model.providerID && id === model.id,
      )
    ) {
      return;
    }
  }
  throw new Error(`OpenCode did not activate ${plugin.id} and ${config.model}`);
}

async function ask(
  host: OpenCode.Interface,
  directory: string,
  operation: Operation,
  text: string,
  signal: AbortSignal,
): Promise<string> {
  signal.throwIfAborted();
  const skill = skills[operation];
  const { id: sessionID } = await host.sessions.create(
    {
      title: skill,
      model,
      location: { directory },
      permissions: [{ action: "*", resource: "*", effect: "deny" }],
    },
    { signal },
  );
  await host.sessions.prompt(
    { sessionID, text, skills: [{ id: skill }] },
    { signal },
  );
  await host.experimental.session.wait({ sessionID }, { signal });
  const messages = await host.sessions.context({ sessionID }, { signal });
  const reply = messages.findLast((message) => message.type === "assistant");
  if (!reply) throw new Error(`OpenCode gave no answer to ${skill}`);
  if (reply.error) throw new Error(reply.error.message);
  return reply.content
    .flatMap((part) => (part.type === "text" ? [part.text] : []))
    .join("");
}

async function predict(problem: Problem, directory: string, log: PipelineLog) {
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
      log.event("usage", tokens ?? {});
      usage(tokens);
    }),
  });
  try {
    await ready(host, directory);
    const signal = AbortSignal.timeout(3_600_000);
    return await solve(
      problem,
      signal,
      (prompt, operation) => ask(host, directory, operation, prompt, signal),
      log,
    );
  } finally {
    await host.close();
  }
}

export async function run(
  puzzle_id: string,
  puzzle: unknown,
  directory: string,
  log: PipelineLog,
) {
  try {
    const problem = PuzzleSchema.parse(puzzle);
    log.puzzle(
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
    log.checkpoint("opencode");
    const { solution, trace } = await predict(problem, directory, log);
    const { test } = z
      .object({
        test: z.array(z.object({ output: GridSchema.optional() })),
      })
      .parse(puzzle);
    const difference = compare(solution, test, start);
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
    return difference;
  } catch (error) {
    log.fail(error);
    throw error;
  }
}
