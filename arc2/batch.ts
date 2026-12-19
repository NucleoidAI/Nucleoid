import { randomUUID } from "node:crypto";
import { resolve } from "node:path";
import { parseArgs } from "node:util";
import { batchTable, runBatch, type BatchRun } from "./src/batch.ts";
import { loadConfig, root } from "./src/config/load.ts";

/**
 * Solves several puzzles at once, each in a solver process of its own:
 *
 *     batch.ts [puzzle_id ...] [--config <file>]
 *
 * Without puzzle IDs it solves the configured batch. Each solver's output
 * goes to `logs/batch-<time>-<id>/<puzzle_id>.stdout.log` and `.stderr.log`.
 * The exit status is `0` when every puzzle is an exact match.
 */
const { positionals, values } = parseArgs({
  args: process.argv.slice(2),
  allowPositionals: true,
  options: { config: { type: "string" } },
});

const config = await loadConfig(values.config);
const settings: string[] = values.config
  ? ["--config", resolve(values.config)]
  : [];

/** The local time as `yyyyMMdd-HHmmss`. */
function timestamp(now: Date): string {
  const two = (value: number): string => String(value).padStart(2, "0");
  return (
    `${now.getFullYear()}${two(now.getMonth() + 1)}${two(now.getDate())}` +
    `-${two(now.getHours())}${two(now.getMinutes())}${two(now.getSeconds())}`
  );
}

const directory: string = resolve(
  root,
  config.paths.logs,
  `batch-${timestamp(new Date())}-${randomUUID().replaceAll("-", "")}`,
);

const runs: BatchRun[] = await runBatch({
  puzzles: positionals.length > 0 ? positionals : config.batch.puzzles,
  concurrency: config.batch.concurrency,
  directory,
  cwd: root,
  // Each solver runs as this process does: the same runtime and its flags.
  command: (puzzle_id: string) => [
    process.execPath,
    ...process.execArgv,
    resolve(root, "arc.ts"),
    puzzle_id,
    ...settings,
  ],
});

console.log(`\nLogs: ${directory}\n`);
console.log(batchTable(runs));

process.exitCode = runs.every(({ result }) => result === "PASS") ? 0 : 1;
