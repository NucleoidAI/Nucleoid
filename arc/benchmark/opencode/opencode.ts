import { mkdir, mkdtemp, rm } from "node:fs/promises";
import { registerHooks } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const PROVIDER = "openrouter";
export const MODEL = "qwen/qwen4-35b-a3b";
const AGENT = "arc";
// Below the thirty minutes that the ARC Benchmark workflow allows a puzzle.
const TIMEOUT_MS = 25 * 60 * 1000;

// The model and settings of the ARC solvers, so that the results compare.
const SETTINGS = {
  temperature: 0,
  top_p: 1,
  top_k: 1,
  seed: 42,
  frequency_penalty: 0,
  presence_penalty: 0,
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

/**
 * OpenCode's configuration. The agent has no instructions of its own, so
 * OpenCode sends its default ones. Every tool is denied twice, by policy and by
 * permission: with files, a shell or the web, the agent could look up the
 * puzzle's test output.
 */
function configure(reasoning: boolean): object {
  return {
    share: "disabled",
    snapshots: false,
    providers: {
      [PROVIDER]: {
        models: {
          [MODEL]: {
            name: "Qwen4 35B A3B",
            capabilities: {
              tools: true,
              input: ["text"],
              output: ["text"],
              temperature: true,
            },
            limit: { context: 500000, output: 65536 },
            cost: { input: 0.02, output: 0.15 },
            body: { ...SETTINGS, ...(reasoning ? REASONING_SETTINGS : {}) },
          },
        },
      },
    },
    agents: {
      [AGENT]: {
        mode: "primary",
        permissions: [{ action: "*", resource: "*", effect: "deny" }],
      },
    },
    policies: [{ action: "tool.use", resource: "*", effect: "deny" }],
  };
}

/**
 * Sends one prompt to a new OpenCode session and returns the reply. The run
 * has a home and an empty working directory of its own, outside the
 * repository, so no session, login or instruction file reaches it.
 */
export async function ask(prompt: string, reasoning: boolean): Promise<string> {
  if (!process.env.OPENROUTER_API_KEY?.trim()) {
    throw new Error("OPENROUTER_API_KEY is required, for example in arc/.env");
  }
  // OpenCode tells the model its working directory, and the temporary folder of
  // a Windows user names that user.
  const base: string =
    (process.platform === "win32" ? process.env.PUBLIC : undefined) ?? tmpdir();
  const home: string = await mkdtemp(join(base, "opencode-"));
  try {
    return await converse(home, prompt, reasoning);
  } finally {
    // A file that OpenCode still holds must not cost the run its result.
    await rm(home, { recursive: true, force: true, maxRetries: 5 }).catch(
      () => undefined,
    );
  }
}

async function converse(
  home: string,
  prompt: string,
  reasoning: boolean,
): Promise<string> {
  const directory: string = join(home, "work");
  const config: string = join(home, "agent");
  const data: string = join(home, "data", "opencode");
  for (const path of [directory, config, data, join(home, "tmp")]) {
    await mkdir(path, { recursive: true });
  }
  const { OpenCode } = await load(home);

  const opencode = await OpenCode.create({
    config: {
      directory: config,
      project: false,
      claude: false,
      content: JSON.stringify(configure(reasoning)),
    },
    instructions: { claude: false },
    database: { path: join(data, "opencode.db") },
    models: { fetch: false },
    fs: { filewatcher: false },
  });
  try {
    const { id: sessionID } = await opencode.sessions.create({
      // With a title given, OpenCode asks no model for one.
      title: "arc",
      agent: AGENT,
      model: { id: MODEL, providerID: PROVIDER },
      location: { directory },
    });
    const signal: AbortSignal = AbortSignal.timeout(TIMEOUT_MS);
    const events = opencode.events.subscribe({
      types: [
        "session.reasoning.ended",
        "session.text.ended",
        "session.step.ended",
        "session.tool.input.started",
        "session.retry.scheduled",
        "session.execution.succeeded",
        "session.execution.failed",
        "session.execution.interrupted",
      ],
      signal,
    });

    let reply = "";
    for await (const event of events) {
      if (event.type === "server.connected") {
        // The subscription stands, so no event of the answer is missed.
        await opencode.sessions.prompt({ sessionID, text: prompt });
        continue;
      }
      if (event.data.sessionID !== sessionID) continue;
      switch (event.type) {
        case "session.reasoning.ended":
          if (event.data.text) {
            console.log(`\n── Reasoning ──\n${event.data.text}`);
          }
          break;
        case "session.text.ended":
          console.log(`\n── Reply ──\n${event.data.text}`);
          reply += event.data.text;
          break;
        case "session.step.ended": {
          const { tokens, cost, finish } = event.data;
          const input = tokens.input + tokens.cache.read + tokens.cache.write;
          const output = tokens.output + tokens.reasoning;
          const reasoned = tokens.reasoning
            ? ` (${tokens.reasoning} reasoning)`
            : "";
          console.log(
            `\nTokens: ${input} input / ${output} output${reasoned} · $${cost}`,
          );
          if (finish === "length") {
            throw new Error("The reply was cut off at the output limit");
          }
          break;
        }
        case "session.tool.input.started":
          // No tool is offered, so a call means that the isolation failed.
          throw new Error(`OpenCode called the tool ${event.data.name}`);
        case "session.retry.scheduled":
          console.log(
            `\nRetry ${event.data.attempt}: ${event.data.error.message}`,
          );
          break;
        case "session.execution.succeeded":
          return reply;
        case "session.execution.failed":
          throw new Error(`OpenCode failed: ${event.data.error.message}`);
        case "session.execution.interrupted":
          throw new Error(`OpenCode was interrupted: ${event.data.reason}`);
      }
    }
    throw new Error(
      signal.aborted
        ? "OpenCode did not answer in time"
        : "OpenCode ended the conversation early",
    );
  } finally {
    await opencode.close();
  }
}

/** Loads the SDK, which reads where its files go as it is imported. */
async function load(home: string): Promise<typeof import("@opencode/sdk")> {
  for (const name of Object.keys(process.env)) {
    if (name.startsWith("OPENCODE_")) delete process.env[name];
  }
  for (const name of ["TEMP", "TMP", "TMPDIR"]) {
    process.env[name] = join(home, "tmp");
  }
  process.env.XDG_DATA_HOME = join(home, "data");
  process.env.XDG_CONFIG_HOME = join(home, "config");
  process.env.XDG_CACHE_HOME = join(home, "cache");
  process.env.XDG_STATE_HOME = join(home, "state");
  registerHooks({
    resolve(specifier, context, next) {
      // Its native module can crash the process on Linux as the run ends.
      if (specifier === "@ff-labs/fff-node") {
        throw new Error("The agent has no files to search");
      }
      return next(specifier, context);
    },
  });
  return import("@opencode/sdk");
}
