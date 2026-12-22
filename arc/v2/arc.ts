import { existsSync, readFileSync } from "node:fs";
import { mkdir, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import * as milestone from "./src/lib/milestone.ts";
import { RunLog } from "./src/lib/run-log.ts";
import { messageOf } from "./src/types.ts";

let log: RunLog | undefined;

async function main() {
  const { positionals } = parseArgs({ allowPositionals: true });
  const [id] = positionals;
  if (positionals.length !== 1 || !/^[0-9a-f]{8}$/.test(id)) {
    throw new Error("Usage: bun --no-env-file run v2 <puzzle-id>");
  }
  const root = join(import.meta.dirname, "..");
  log = new RunLog("v2", id, join(import.meta.dirname, "logs"));
  const puzzle: unknown = JSON.parse(
    readFileSync(join(root, "data", "training", `${id}.json`), "utf8"),
  );
  const envFile = process.env.DOTENV_CONFIG_PATH ?? join(root, ".env");
  if (existsSync(envFile)) process.loadEnvFile(envFile);
  if (!process.env.OPENROUTER_API_KEY) {
    throw new Error("OPENROUTER_API_KEY is required");
  }

  const windows = process.platform === "win32";
  const base = (windows ? process.env.PUBLIC : undefined) ?? tmpdir();
  const directory = await mkdtemp(join(base, "nuc-arc-v2-"));
  const env = process.env;
  try {
    const work = join(directory, "work");
    const home = join(directory, "home");
    const temporary = join(directory, "tmp");
    for (const folder of [work, home, temporary]) {
      await mkdir(folder);
    }
    process.env = {
      PATH: env.PATH,
      SystemRoot: env.SystemRoot,
      COMSPEC: env.COMSPEC,
      FORCE_COLOR: env.FORCE_COLOR,
      NO_COLOR: env.NO_COLOR,
      HOME: home,
      USERPROFILE: home,
      TEMP: temporary,
      TMP: temporary,
      TMPDIR: temporary,
      XDG_CONFIG_HOME: join(home, "config"),
      XDG_DATA_HOME: join(home, "data"),
      XDG_CACHE_HOME: join(home, "cache"),
      XDG_STATE_HOME: join(home, "state"),
      OPENROUTER_API_KEY: env.OPENROUTER_API_KEY,
      NUCLEOID_EXECUTABLE:
        env.NUCLEOID_EXECUTABLE ??
        join(
          root,
          "..",
          "target",
          "debug",
          windows ? "nucleoid.exe" : "nucleoid",
        ),
    };
    const { run } = await import("./src/app.ts");
    process.exitCode = Math.min(await run(id, puzzle, work, log), 255);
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
