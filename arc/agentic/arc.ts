import { parseArgs } from "node:util";
import {
  createFlow,
  createJournal,
  createReporter,
  describeTools,
  resolveConfig,
} from "./src/app.ts";
import { loadEnvironment } from "./src/config/env.ts";
import { loadConfig, root } from "./src/config/load.ts";
import type { Config } from "./src/config/schema.ts";
import type { Journal } from "./src/reporting/journal.ts";
import type { Milestones } from "./src/reporting/milestones.ts";

/**
 * Solves one ARC puzzle with an agent managing the flow:
 *
 *     arc.ts [puzzle_id] [--config <file>] [--puzzles <directory>]
 *            [--conductor <name>] [--model <provider/model>] [--agent <name>]
 *            [--reasoning | --no-reasoning] [--loop | --no-loop]
 *            [--only-puzzle-dataset] [--print-config] [--print-tools]
 *
 * The exit status is the number of cells in which the result differs from the
 * expected output, both cropped to their nonzero cells, so `0` is an exact
 * match, and `1` for a run that failed.
 */

// The terminal shows a failure until the configuration names its reporter.
let milestones: Milestones = createReporter();
let journal: Journal | undefined;
let requested: string | undefined;

async function main(): Promise<number> {
  const {
    positionals: [puzzle_id],
    values,
  } = parseArgs({
    args: process.argv.slice(2),
    allowPositionals: true,
    allowNegative: true,
    options: {
      config: { type: "string" },
      puzzles: { type: "string" },
      conductor: { type: "string" },
      model: { type: "string" },
      agent: { type: "string" },
      reasoning: { type: "boolean" },
      loop: { type: "boolean" },
      "only-puzzle-dataset": { type: "boolean", default: false },
      "print-config": { type: "boolean", default: false },
      "print-tools": { type: "boolean", default: false },
    },
  });

  const inspect = values["print-config"] || values["print-tools"];
  if (!inspect) requested = puzzle_id;
  const file: Config = await loadConfig(values.config);
  if (!inspect) {
    journal = createJournal(root, puzzle_id ?? file.puzzle_id, file.paths.logs);
  }
  const config: Config = resolveConfig({
    ...file,
    puzzle_id: puzzle_id ?? file.puzzle_id,
    paths: {
      ...file.paths,
      puzzles: values.puzzles ?? file.paths.puzzles,
    },
    few_shot: {
      ...file.few_shot,
      scope: values["only-puzzle-dataset"] ? "puzzle" : file.few_shot.scope,
    },
    workbench: {
      ...file.workbench,
      loop: values.loop ?? file.workbench.loop,
    },
    // The model, its reasoning and the agent are options of the conductor that
    // takes them.
    conductor: {
      use: values.conductor ?? file.conductor.use,
      options: {
        ...file.conductor.options,
        ...(values.model === undefined ? {} : { model: values.model }),
        ...(values.reasoning === undefined
          ? {}
          : { reasoning: values.reasoning }),
        ...(values.agent === undefined ? {} : { agent: values.agent }),
      },
    },
  });

  if (values["print-config"]) {
    console.log(JSON.stringify(config, null, 2));
    return 0;
  }
  if (values["print-tools"]) {
    console.log(JSON.stringify(describeTools(config, root), null, 2));
    return 0;
  }

  loadEnvironment(root, config.paths.env);
  milestones = createReporter(config.reporter);

  return createFlow(config, root, milestones, journal).run(config.puzzle_id);
}

try {
  // Exit statuses keep eight bits, so 256 differences would read as 0.
  process.exitCode = Math.min(await main(), 255);
} catch (error) {
  if (!journal && requested && /^[0-9a-f]{8}$/.test(requested)) {
    journal = createJournal(root, requested);
  }
  journal?.fail(error);
  milestones.failure(error);
  process.exitCode = 1;
}
