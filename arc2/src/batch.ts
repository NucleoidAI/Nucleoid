import { spawn, type ChildProcess } from "node:child_process";
import { closeSync, openSync } from "node:fs";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { messageOf } from "./core/errors.ts";

/** `PASS` is an exact match, `FAIL` any other exit, `NOT RUN` a solver that did not start. */
export type BatchResult = "PASS" | "FAIL" | "NOT RUN";

/** How one puzzle of a batch went. */
export interface BatchRun {
  readonly puzzle_id: string;
  readonly result: BatchResult;
  readonly exit_code: number | undefined;
  readonly seconds: number | undefined;
}

export interface BatchPlan {
  readonly puzzles: readonly string[];
  /** How many solvers run at once. */
  readonly concurrency: number;
  /** Where each solver's output goes, as `<puzzle_id>.stdout.log` and `.stderr.log`. */
  readonly directory: string;
  /** The command line that solves one puzzle, its program first. */
  readonly command: (puzzle_id: string) => readonly string[];
  readonly cwd: string;
}

/**
 * Solves several puzzles side by side, each in a solver process of its own,
 * with its output in a file of its own. Solvers still running when the batch
 * is interrupted are stopped.
 */
export async function runBatch(plan: BatchPlan): Promise<BatchRun[]> {
  await mkdir(plan.directory, { recursive: true });

  const solvers = new Set<ChildProcess>();
  const stop = (): void => {
    for (const solver of solvers) {
      solver.kill();
    }
  };
  const interrupt = (): void => {
    stop();
    process.exit(130);
  };
  process.once("exit", stop);
  process.once("SIGINT", interrupt);

  try {
    const runs: BatchRun[] = [];
    let next = 0;
    await Promise.all(
      Array.from(
        { length: Math.min(plan.concurrency, plan.puzzles.length) },
        async () => {
          while (next < plan.puzzles.length) {
            const index: number = next++;
            runs[index] = await solve(plan, plan.puzzles[index], solvers);
          }
        },
      ),
    );
    return runs;
  } finally {
    process.off("exit", stop);
    process.off("SIGINT", interrupt);
  }
}

async function solve(
  plan: BatchPlan,
  puzzle_id: string,
  solvers: Set<ChildProcess>,
): Promise<BatchRun> {
  const stderr: string = join(plan.directory, `${puzzle_id}.stderr.log`);
  const [program, ...args] = plan.command(puzzle_id);
  const out: number = openSync(
    join(plan.directory, `${puzzle_id}.stdout.log`),
    "w",
  );
  const err: number = openSync(stderr, "w");
  const startedAt: number = performance.now();

  try {
    const exit_code: number | null = await new Promise((resolve, reject) => {
      const solver: ChildProcess = spawn(program, args, {
        cwd: plan.cwd,
        stdio: ["ignore", out, err],
        windowsHide: true,
      });
      solvers.add(solver);
      solver.once("spawn", () => {
        console.log(`Started ${puzzle_id} (PID ${solver.pid})`);
      });
      solver.once("error", reject);
      solver.once("close", (code: number | null) => {
        solvers.delete(solver);
        resolve(code);
      });
    });
    return {
      puzzle_id,
      result: exit_code === 0 ? "PASS" : "FAIL",
      // A solver that a signal ended has no exit status of its own.
      exit_code: exit_code ?? undefined,
      seconds: Math.round((performance.now() - startedAt) / 100) / 10,
    };
  } catch (error) {
    await writeFile(stderr, `${messageOf(error)}\n`);
    console.warn(`Could not start ${puzzle_id}. See ${stderr}`);
    return {
      puzzle_id,
      result: "NOT RUN",
      exit_code: undefined,
      seconds: undefined,
    };
  } finally {
    closeSync(out);
    closeSync(err);
  }
}

/** The runs as a table of aligned columns, one line per puzzle. */
export function batchTable(runs: readonly BatchRun[]): string {
  const rows: string[][] = [
    ["Puzzle", "Result", "Exit", "Seconds"],
    ...runs.map(({ puzzle_id, result, exit_code, seconds }: BatchRun) => [
      puzzle_id,
      result,
      exit_code === undefined ? "" : String(exit_code),
      seconds === undefined ? "" : seconds.toFixed(1),
    ]),
  ];
  const widths: number[] = rows[0].map((_, column: number) =>
    Math.max(...rows.map((row: string[]) => row[column].length)),
  );
  const line = (row: readonly string[]): string =>
    row
      .map((cell: string, column: number) =>
        // Text reads from the left, numbers line up on the right.
        column < 2
          ? cell.padEnd(widths[column])
          : cell.padStart(widths[column]),
      )
      .join("  ")
      .trimEnd();
  const [header, ...body] = rows;
  return [
    line(header),
    line(widths.map((width: number) => "-".repeat(width))),
    ...body.map(line),
  ].join("\n");
}
