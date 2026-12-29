import { readFile } from "node:fs/promises";
import { parseArgs } from "node:util";
import { crop, difference, findGrid, isGrid, type Grid } from "./grid.ts";
import { ask, MODEL } from "./opencode.ts";

/**
 * Asks a model for a puzzle's test output through OpenCode, without Nucleoid
 * and with the prompt of `benchmark/llm`:
 *
 *     bun start <puzzle_id> [--reasoning | --no-reasoning]
 *
 * The model answers without reasoning unless `--reasoning` turns it on.
 *
 * The exit status is the difference, as in the ARC solvers: the number of
 * cells in which the answer and the expected output differ, both cropped to
 * their nonzero cells. `0` is a correct answer, and a failed run exits with `1`.
 */

interface Pair {
  input: Grid;
  output: Grid;
}

/** What the model may see of a puzzle. The test output is not part of it. */
interface Question {
  train: Pair[];
  test_input: Grid;
}

async function readPuzzle(
  puzzle_id: string,
): Promise<{ train: Pair[]; test: Pair[] }> {
  const file = new URL(
    `../../data/training/${puzzle_id}.json`,
    import.meta.url,
  );
  return JSON.parse(await readFile(file, "utf8"));
}

async function loadQuestion(puzzle_id: string): Promise<Question> {
  const { train, test } = await readPuzzle(puzzle_id);
  return {
    train: train.map(({ input, output }) => ({ input, output })),
    test_input: test[0].input,
  };
}

/** Read only once the answer is known. */
async function loadExpected(puzzle_id: string): Promise<Grid> {
  const { test } = await readPuzzle(puzzle_id);
  if (!isGrid(test[0].output)) {
    throw new Error(`Puzzle ${puzzle_id} has no valid test output`);
  }
  return test[0].output;
}

function buildPrompt({ train, test_input }: Question): string {
  return `train: ${JSON.stringify(train)}
test_input: ${JSON.stringify(test_input)}

What is test_output?`;
}

function show(title: string, grid: Grid): void {
  console.log(`\n── ${title} ──`);
  console.log(grid.map((row) => row.join(" ")).join("\n"));
}

async function main(): Promise<number> {
  const {
    positionals: [puzzle_id],
    values: { reasoning },
  } = parseArgs({
    args: process.argv.slice(2),
    allowPositionals: true,
    allowNegative: true,
    options: { reasoning: { type: "boolean", default: false } },
  });
  if (!puzzle_id || !/^[0-9a-f]{8}$/.test(puzzle_id)) {
    throw new Error(
      "Usage: bun start <puzzle_id> [--reasoning], for example 6f8cd79b",
    );
  }

  const prompt: string = buildPrompt(await loadQuestion(puzzle_id));
  console.log(`Puzzle: ${puzzle_id}\nHarness: OpenCode\nModel: ${MODEL}`);
  console.log(`Reasoning: ${reasoning ? "on" : "off"}`);
  console.log(`\n── Prompt ──\n${prompt}`);

  const answer: Grid = findGrid(await ask(prompt, reasoning));
  const expected: Grid = await loadExpected(puzzle_id);
  show("Expected", expected);
  show("Answer", answer);

  const cells: number = difference(crop(answer), crop(expected));
  console.log(`\nDifference: ${cells} (${cells === 0 ? "correct" : "wrong"})`);
  if (cells === 0 && difference(answer, expected) !== 0) {
    console.log("Only the blank edges differ, which do not count.");
  }
  return cells;
}

try {
  // Exit statuses keep eight bits, so 256 differences would read as 0.
  process.exitCode = Math.min(await main(), 255);
} catch (error) {
  console.error(
    `\nFailed: ${error instanceof Error ? error.message : String(error)}`,
  );
  process.exitCode = 1;
}
