import { resolve } from "node:path";
import "./builtins.ts";
import { conductors } from "./conductor/conductor.ts";
import type { Config } from "./config/schema.ts";
import type { Selection } from "./core/registry.ts";
import { GrammarFile } from "./data/grammar.ts";
import { DatasetDirectory } from "./data/library.ts";
import { PuzzleDirectory } from "./data/puzzles.ts";
import { DecisionModelSearch, type ExampleSearch } from "./data/search.ts";
import { Flow } from "./flow.ts";
import { runtimes, type NucleoidRuntime } from "./nucleoid/runtime.ts";
import { World } from "./nucleoid/world.ts";
import { Journal } from "./reporting/journal.ts";
import { reporters, type Milestones } from "./reporting/milestones.ts";
import { listing, type ToolListing } from "./workbench/server.ts";
import { Workbench, type WorkbenchServices } from "./workbench/workbench.ts";

/**
 * The configuration with every selection checked against its registry and
 * every option spelled out. An unknown name or a wrong option fails here,
 * before anything runs.
 */
export function resolveConfig(config: Config): Config {
  return {
    ...config,
    reporter: reporters.resolve(config.reporter),
    nucleoid: runtimes.resolve(config.nucleoid),
    conductor: conductors.resolve(config.conductor),
  };
}

/**
 * Builds a reporter, by default the terminal's. It is built on its own, ahead
 * of everything else, so that a failure while building the rest is shown.
 */
export function createReporter(
  selection: Selection = { use: "terminal", options: {} },
): Milestones {
  return reporters.create(selection, undefined);
}

export function createJournal(
  root: string,
  puzzle_id: string,
  logs = "logs",
): Journal {
  return new Journal(resolve(root, logs), puzzle_id);
}

function createWorkbenchServices(
  config: Config,
  root: string,
  runtime: NucleoidRuntime,
): Omit<WorkbenchServices, "related"> {
  const { paths } = config;
  return {
    world: new World(runtime),
    library: new DatasetDirectory(
      resolve(root, paths.datasets),
      config.few_shot.scope === "puzzle" ? config.puzzle_id : undefined,
    ),
    grammar: new GrammarFile(resolve(root, paths.grammar)),
  };
}

function createSearch({ few_shot }: Config): ExampleSearch | undefined {
  return few_shot.search
    ? new DecisionModelSearch(few_shot.search, process.env.OPENROUTER_API_KEY)
    : undefined;
}

/**
 * Builds a run from a configuration: every component the configuration
 * selects, each given the services it works with. This is the one place
 * where the parts of the solver are put together.
 */
export function createFlow(
  config: Config,
  root: string,
  milestones: Milestones,
  journal = createJournal(root, config.puzzle_id, config.paths.logs),
): Flow {
  const runtime: NucleoidRuntime = runtimes.create(config.nucleoid, { root });

  return new Flow(
    {
      puzzles: new PuzzleDirectory(resolve(root, config.paths.puzzles)),
      runtime,
      ...createWorkbenchServices(config, root, runtime),
      search: createSearch(config),
      conductor: conductors.create(config.conductor, {
        root,
        loop: config.workbench.loop,
      }),
      milestones,
      journal,
    },
    config.workbench,
  );
}

/**
 * The tools a run offers its agent, as the agent is told them: each tool's
 * name, what it does, and the JSON Schema of its arguments.
 */
export function describeTools(config: Config, root: string): ToolListing[] {
  const workbench = new Workbench(
    { puzzle_id: config.puzzle_id, train: [], test_input_matrix: [[0]] },
    {
      ...createWorkbenchServices(
        config,
        root,
        runtimes.create(config.nucleoid, { root }),
      ),
      related: [],
    },
    config.workbench,
    () => undefined,
  );
  return listing(workbench.tools);
}
