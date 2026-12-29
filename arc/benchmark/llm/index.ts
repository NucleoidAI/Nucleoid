import { readFile } from "node:fs/promises";
import { parseArgs } from "node:util";
import { crop, difference, findGrid, isGrid, type Grid } from "./grid.ts";

/**
 * Asks a model for a puzzle's test output directly, without Nucleoid:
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

interface Completion {
  error?: { message?: string };
  choices?: {
    finish_reason?: string;
    message?: { content?: string | null; reasoning?: string | null };
    error?: { message?: string };
  }[];
  usage?: {
    prompt_tokens?: number;
    completion_tokens?: number;
    completion_tokens_details?: { reasoning_tokens?: number } | null;
    cost?: number;
  };
}

// The model and settings of the ARC solvers, so that the results compare.
const MODEL = "qwen/qwen4-35b-a3b";
const SETTINGS = {
  temperature: 0,
  top_p: 1,
  top_k: 1,
  seed: 42,
  frequency_penalty: 0,
  presence_penalty: 0,
  max_tokens: 65536,
  reasoning: { enabled: false },
  provider: { only: ["coreweave/bf16"], allow_fallbacks: false },
};
// What reasoning changes, as in agentic/agent/reasoning.json.
const REASONING_SETTINGS = {
  temperature: 1,
  top_p: 0.95,
  top_k: 20,
  reasoning: { enabled: true },
};
// Below the thirty minutes that the ARC Benchmark workflow allows a puzzle.
const TIMEOUT_MS = 25 * 60 * 1000;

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

async function ask(prompt: string, reasoning: boolean): Promise<string> {
  const key: string | undefined = process.env.OPENROUTER_API_KEY?.trim();
  if (!key) {
    throw new Error("OPENROUTER_API_KEY is required, for example in arc/.env");
  }
  const request = {
    method: "POST",
    headers: {
      Authorization: `Bearer ${key}`,
      "Content-Type": "application/json",
      "X-OpenRouter-Cache": "false",
    },
    body: JSON.stringify({
      model: MODEL,
      messages: [{ role: "user", content: prompt }],
      ...SETTINGS,
      ...(reasoning ? REASONING_SETTINGS : {}),
    }),
    signal: AbortSignal.timeout(TIMEOUT_MS),
    // Bun's own limit of five minutes would end a long chain of thought.
    timeout: false,
  };
  const response = await fetch(
    "https://openrouter.ai/api/v1/chat/completions",
    request,
  );
  const body: string = await response.text();
  if (!response.ok) {
    throw new Error(`OpenRouter request failed (${response.status}): ${body}`);
  }

  const { error, choices, usage }: Completion = JSON.parse(body);
  const choice = choices?.[0];
  // OpenRouter reports an error raised during generation with status 200.
  const failure = error ?? choice?.error;
  if (failure) throw new Error(`OpenRouter error: ${failure.message}`);

  const thought: string = choice?.message?.reasoning ?? "";
  if (thought) console.log(`\n── Reasoning ──\n${thought}`);
  const reply: string = choice?.message?.content ?? "";
  console.log(`\n── Reply ──\n${reply}`);
  if (usage) {
    const cost = usage.cost === undefined ? "" : ` · $${usage.cost}`;
    const tokens = usage.completion_tokens_details?.reasoning_tokens;
    const reasoned = tokens ? ` (${tokens} reasoning)` : "";
    console.log(
      `\nTokens: ${usage.prompt_tokens} input / ${usage.completion_tokens} output${reasoned}${cost}`,
    );
  }
  if (choice?.finish_reason === "length") {
    throw new Error("The reply was cut off at the output limit");
  }
  return reply;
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
  console.log(`Puzzle: ${puzzle_id}\nModel: ${MODEL}`);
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
