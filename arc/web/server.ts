import { spawnSync } from "node:child_process";
import type { AddressInfo } from "node:net";
import { basename, join, relative, resolve, sep } from "node:path";
import { stripVTControlCharacters } from "node:util";
import { Assets } from "./src/assets.ts";
import { Catalog } from "./src/catalog.ts";
import type { PuzzleSet, PuzzleSummary, RunEvent } from "./src/model.ts";
import { Runner, type Launch } from "./src/runner.ts";
import { isRecord } from "./src/shapes.ts";
import { createSite } from "./src/site.ts";

interface Options {
  port: number;
  puzzle_id: string | undefined;
  solver: string[];
  help: boolean;
}

const web: string = import.meta.dirname;
const arc: string = resolve(web, "..");
const address = "127.0.0.1";
const defaultPort = 2720;
const highestPort = 65535;
const solverCommand: readonly string[] = ["--no-env-file", "run", "agentic"];
const solver: string = join(arc, "agentic");
const datasets: string = join(arc, "dataset");
const folders: Readonly<Record<PuzzleSet, string>> = {
  training: join(arc, "data", "training"),
  evaluation: join(arc, "data", "evaluation"),
};
const solverSet: PuzzleSet = "training";
const defaultLogs = "logs";
const settingsLimit = 30000;

const usage = `Usage: bun run web [puzzle_id] [--port <number>] [solver options]

  puzzle_id        a puzzle to run at once, from data/training or data/evaluation
  --port <number>  the port of the website, ${defaultPort} by default
  solver options   passed on to each run, like --no-loop or --reasoning`;

function portOf(value: string | undefined): number {
  const port = Number(value);
  if (
    value === undefined ||
    value.trim() === "" ||
    !Number.isInteger(port) ||
    port < 0 ||
    port > highestPort
  ) {
    throw new Error(`--port takes a number from 0 to ${highestPort}`);
  }
  return port;
}

function parse(argv: readonly string[]): Options {
  const rest: string[] = [...argv];
  const options: Options = {
    port: defaultPort,
    puzzle_id: undefined,
    solver: [],
    help: false,
  };
  if (rest[0] !== undefined && !rest[0].startsWith("-")) {
    options.puzzle_id = rest.shift();
  }
  for (let arg = rest.shift(); arg !== undefined; arg = rest.shift()) {
    if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else if (arg === "--port") {
      options.port = portOf(rest.shift());
    } else if (arg.startsWith("--port=")) {
      options.port = portOf(arg.slice("--port=".length));
    } else {
      options.solver.push(arg);
    }
  }
  return options;
}

function bun(): string {
  const path: string | undefined = process.env.npm_execpath;
  return path !== undefined && /^bun(\.exe)?$/i.test(basename(path))
    ? path
    : "bun";
}

function logsOf(executable: string, options: readonly string[]): string {
  const { status, stdout } = spawnSync(
    executable,
    [...solverCommand, "--print-config", ...options],
    { cwd: arc, encoding: "utf8", timeout: settingsLimit, windowsHide: true },
  );
  try {
    const settings: unknown = status === 0 ? JSON.parse(stdout) : undefined;
    const paths: unknown = isRecord(settings) ? settings.paths : undefined;
    const logs: unknown = isRecord(paths) ? paths.logs : undefined;
    return resolve(solver, typeof logs === "string" ? logs : defaultLogs);
  } catch {
    return resolve(solver, defaultLogs);
  }
}

function quoted(arg: string): string {
  return /^[\w@%+=:,./\\-]+$/.test(arg) ? arg : JSON.stringify(arg);
}

function folderOf(set: PuzzleSet): string[] {
  return set === solverSet
    ? []
    : ["--puzzles", relative(solver, folders[set]).split(sep).join("/")];
}

function solvedIn(puzzles: readonly PuzzleSummary[]): number {
  return puzzles.filter(({ solved }) => solved).length;
}

function echo(runner: Runner): void {
  const plain: boolean = !process.stdout.isTTY || Boolean(process.env.NO_COLOR);
  let pending = "";
  const flush = (): void => {
    if (pending !== "") {
      process.stdout.write(`${stripVTControlCharacters(pending)}\n`);
      pending = "";
    }
  };
  runner.subscribe((event: RunEvent) => {
    if (event.type === "output") {
      if (!plain) {
        process.stdout.write(event.text);
        return;
      }
      const lines: string[] = (pending + event.text).split("\n");
      pending = lines.pop() ?? "";
      for (const line of lines) {
        process.stdout.write(`${stripVTControlCharacters(line)}\n`);
      }
      return;
    }
    if (event.type === "trace" || event.type === "step") {
      return;
    }
    const { status, command, exit_code, stopped } = event.state;
    if (event.type === "reset" && status === "running") {
      pending = "";
      console.log(`\n$ ${command}\n`);
    }
    if (event.type === "state" && status === "finished") {
      flush();
      console.log(
        stopped
          ? "\nThe run was stopped\n"
          : `\nThe run ended with exit status ${exit_code ?? "unknown"}\n`,
      );
    }
  });
}

async function main(): Promise<void> {
  const options: Options = parse(process.argv.slice(2));
  if (options.help) {
    console.log(usage);
    return;
  }

  const catalog = new Catalog(datasets, folders);
  const [training, evaluation] = await Promise.all([
    catalog.list("training"),
    catalog.list("evaluation"),
  ]);
  const { puzzle_id } = options;
  const first: PuzzleSet | undefined =
    puzzle_id === undefined ? undefined : await catalog.find(puzzle_id);
  if (puzzle_id !== undefined && first === undefined) {
    throw new Error(
      `${puzzle_id} is not a puzzle: neither ${folders.training} nor ${folders.evaluation} has ${puzzle_id}.json`,
    );
  }

  const executable: string = bun();
  const logs: string = logsOf(executable, options.solver);
  const display = (id: string, set: PuzzleSet): string =>
    [
      "bun",
      ...solverCommand,
      id,
      ...folderOf(set),
      ...options.solver.map(quoted),
    ].join(" ");
  const launch = (id: string, set: PuzzleSet): Launch => ({
    command: executable,
    args: [...solverCommand, id, ...folderOf(set), ...options.solver],
    cwd: arc,
    display: display(id, set),
    journal: join(logs, `${id}.log.json`),
  });
  const runner = new Runner(launch);
  const site = createSite({
    catalog,
    runner,
    assets: new Assets(join(web, "page")),
  });

  const stop = (): void => {
    runner.close();
    process.exit();
  };
  process.once("SIGINT", stop);
  process.once("SIGTERM", stop);
  process.once("SIGHUP", stop);
  process.on("exit", () => {
    runner.close();
  });

  site.on("error", (error: NodeJS.ErrnoException) => {
    console.error(
      error.code === "EADDRINUSE"
        ? `Port ${options.port} is taken, maybe by a website that is already running. Choose another with --port.`
        : `The website could not start: ${error.message}`,
    );
    process.exit(1);
  });
  site.listen(options.port, address, () => {
    const { port } = site.address() as AddressInfo;
    console.log(
      [
        "",
        `  ARC website  http://${address}:${port}/`,
        `  Puzzles      ${training.length} training and ${evaluation.length} evaluation, ${solvedIn(training) + solvedIn(evaluation)} of them solved`,
        `  Each run     ${display("<puzzle_id>", solverSet)}`,
        `  Run records  ${logs}`,
        "",
        "  Ctrl+C ends the website and the run it started.",
        "",
      ].join("\n"),
    );
    echo(runner);
    if (puzzle_id !== undefined && first !== undefined) {
      runner.start(puzzle_id, first);
    }
  });
}

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : error);
  process.exit(1);
});
