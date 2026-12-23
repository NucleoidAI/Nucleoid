import { config } from "dotenv";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { start } from "./src/flow";
import * as milestone from "./src/lib/milestone.ts";

async function main() {
  config({
    path: process.env.DOTENV_CONFIG_PATH ?? join(__dirname, "..", ".env"),
    quiet: true,
  });

  const {
    positionals: [puzzle_id],
  } = parseArgs({
    args: process.argv.slice(2),
    allowPositionals: true,
    options: { "only-puzzle-dataset": { type: "boolean", default: false } },
  });

  return start(puzzle_id);
}

main()
  .then((difference: number) => {
    // Exit statuses keep eight bits, so 256 differences would read as 0.
    process.exitCode = Math.min(difference, 255);
  })
  .catch((error) => {
    milestone.failure(error);
    process.exitCode = 1;
  });
