import { existsSync, readFileSync } from "node:fs";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import * as milestone from "../ref/src/lib/milestone.ts";
import { PipelineLog } from "../ref/src/lib/pipeline-log.ts";
import { messageOf } from "./src/types.ts";

let log: PipelineLog | undefined;

async function main() {
  const { positionals } = parseArgs({ allowPositionals: true });
  const [id = "9af7a82c"] = positionals;
  if (positionals.length > 1 || (id !== "-" && !/^[0-9a-f]{8}$/.test(id))) {
    throw new Error("Usage: bun --no-env-file start [puzzle-id | -]");
  }
  if (id !== "-") {
    log = new PipelineLog("v2", id, join(import.meta.dirname, "logs"));
  }
  const source =
    id === "-"
      ? 0
      : join(import.meta.dirname, "..", "data", "training", `${id}.json`);
  const puzzle: unknown = JSON.parse(readFileSync(source, "utf8"));
  const envFile = join(import.meta.dirname, "..", ".env");
  if (existsSync(envFile)) process.loadEnvFile(envFile);
  if (!process.env.OPENROUTER_API_KEY) {
    throw new Error("OPENROUTER_API_KEY is required");
  }

  const directory = await mkdtemp(join(tmpdir(), "nuc-arc4-"));
  const env = process.env;
  try {
    process.env = {
      PATH: env.PATH,
      SystemRoot: env.SystemRoot,
      COMSPEC: env.COMSPEC,
      FORCE_COLOR: env.FORCE_COLOR,
      NO_COLOR: env.NO_COLOR,
      HOME: directory,
      USERPROFILE: directory,
      TEMP: directory,
      TMP: directory,
      TMPDIR: directory,
      XDG_CONFIG_HOME: join(directory, "config"),
      XDG_DATA_HOME: join(directory, "data"),
      XDG_CACHE_HOME: join(directory, "cache"),
      XDG_STATE_HOME: join(directory, "state"),
      OPENROUTER_API_KEY: env.OPENROUTER_API_KEY,
      NUCLEOID_EXECUTABLE:
        env.NUCLEOID_EXECUTABLE ??
        join(
          import.meta.dirname,
          "..",
          "..",
          "target",
          "debug",
          process.platform === "win32" ? "nucleoid.exe" : "nucleoid",
        ),
    };
    const { run } = await import("./src/app.ts");
    const { solution, difference } = await run(id, puzzle, directory, log);
    if (id === "-") console.log(JSON.stringify(solution));
    process.exitCode = Math.min(difference ?? 0, 255);
  } finally {
    process.env = env;
    await rm(directory, { recursive: true, force: true, maxRetries: 5 });
  }
}

main().catch((error: unknown) => {
  log?.fail(error);
  milestone.failure(messageOf(error));
  process.exitCode = 1;
});
