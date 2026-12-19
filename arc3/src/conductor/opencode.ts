import { spawn, type ChildProcess } from "node:child_process";
import { once } from "node:events";
import { statSync } from "node:fs";
import { mkdir, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import * as z from "zod";
import { retry } from "../core/decorators/index.ts";
import { AgentError, ConfigError, messageOf } from "../core/errors.ts";
import {
  conductors,
  type AgentIdentity,
  type Conductor,
  type ConductorContext,
  type Mission,
} from "./conductor.ts";
import { isScript, locate } from "./executable.ts";
import { read, type Reading } from "./opencode-events.ts";

const Options = z.strictObject({
  /**
   * The OpenCode executable: a command on `PATH`, or a path from the project
   * directory unless absolute. The `OPENCODE_EXECUTABLE` environment variable
   * takes precedence.
   */
  executable: z.string().min(1).default("opencode"),
  /** The agent that solves the puzzle: `<config>/agents/<agent>.md`. */
  agent: z
    .string()
    .regex(/^[A-Za-z0-9_.-]+$/)
    .default("solver"),
  /** The model, as OpenCode names it: `<provider>/<model>`. */
  model: z
    .string()
    .regex(/^[A-Za-z0-9_.:@#/-]+$/)
    .default("openrouter/qwen/qwen4-35b-a3b"),
  /**
   * The directory OpenCode reads its configuration and its agents from,
   * from the project directory unless absolute.
   */
  config: z.string().min(1).default("agent"),
  /**
   * Where OpenCode keeps its own data, cache and state for these runs, apart
   * from your OpenCode: a run then sees none of your logins, sessions or
   * global configuration. `null` runs in your own OpenCode home instead.
   */
  home: z.string().min(1).nullable().default(".opencode-home"),
  /**
   * The directory under which each run gets a working directory of its own,
   * removed when the run ends. OpenCode tells the model this path, so it
   * should name nothing private. `null` picks the system's shared or
   * temporary directory.
   */
  workspace: z.string().min(1).nullable().default(null),
  /**
   * How many messages the agent may get: the task, then a reminder each time
   * it stops without a prediction.
   */
  turns: z.int().min(1).default(3),
  /** How many seconds the agent may take over all its turns. */
  timeout: z.number().positive().default(3600),
  /**
   * The environment variables OpenCode inherits besides the system's own.
   * Everything else in this process's environment stays out of it.
   */
  environment: z
    .array(z.string().regex(/^[A-Za-z_][A-Za-z0-9_]*$/))
    .default(["OPENROUTER_API_KEY"]),
  /** Environment variables set for OpenCode. */
  settings: z.record(z.string(), z.string()).default({
    OPENCODE_DISABLE_MODELS_FETCH: "1",
    OPENCODE_DISABLE_AUTOUPDATE: "1",
  }),
});

type Options = z.infer<typeof Options>;

/** What an operating system needs set for a program to start and reach the network. */
const SYSTEM_VARIABLES: readonly string[] = [
  "PATH",
  "PATHEXT",
  "SYSTEMROOT",
  "SYSTEMDRIVE",
  "WINDIR",
  "COMSPEC",
  "OS",
  "NUMBER_OF_PROCESSORS",
  "PROCESSOR_ARCHITECTURE",
  "USERPROFILE",
  "HOMEDRIVE",
  "HOMEPATH",
  "APPDATA",
  "LOCALAPPDATA",
  "PROGRAMDATA",
  "HOME",
  "USER",
  "LOGNAME",
  "SHELL",
  "LANG",
  "LC_ALL",
  "TERM",
  "HTTP_PROXY",
  "HTTPS_PROXY",
  "NO_PROXY",
  "ALL_PROXY",
  "NODE_EXTRA_CA_CERTS",
  "SSL_CERT_FILE",
  "SSL_CERT_DIR",
];

const windows: boolean = process.platform === "win32";

/** The session's title; with a title given, OpenCode asks no model for one. */
const title = "arc3";

/** How much of what OpenCode writes to its error output a failure quotes. */
const errorOutputLimit = 4000;

/** The agent stopped although the puzzle has no prediction yet. */
class Unfinished extends AgentError {
  static {
    this.prototype.name = "Unfinished";
  }

  constructor(turns: number) {
    super(
      `The agent stopped without submitting a prediction after ${turns} ${turns === 1 ? "turn" : "turns"}`,
    );
  }
}

/** Everything one conversation with OpenCode runs with. */
interface Setup {
  readonly executable: string;
  /** The directory OpenCode works in. */
  readonly directory: string;
  readonly environment: NodeJS.ProcessEnv;
  readonly options: Options;
  readonly mission: Mission;
  /** Aborted when the mission stops or the time is up. */
  readonly signal: AbortSignal;
  /** Aborted when the time is up. */
  readonly deadline: AbortSignal;
}

/**
 * Lets an OpenCode agent manage the flow. Each turn is one `opencode run`:
 * the message goes in as one JSON document, the agent works with the
 * workbench's tools until it stops, and its events come back line by line.
 * While the puzzle has no prediction, the next turn continues the same
 * session with a reminder.
 *
 * OpenCode runs apart from everything else on the machine: it reads only the
 * configuration directory of this project, keeps its own home, starts in an
 * empty directory, and inherits only the environment variables it is given.
 */
@conductors.register("opencode", Options)
export class OpenCode implements Conductor {
  readonly identity: AgentIdentity;

  constructor(
    private readonly context: ConductorContext,
    private readonly options: Options,
  ) {
    this.identity = {
      conductor: "opencode",
      agent: options.agent,
      model: options.model,
    };
  }

  async conduct(mission: Mission): Promise<void> {
    const executable: string = this.executable();
    const config: string = this.config();
    const workspace: string = await this.workspace();
    const deadline: AbortSignal = AbortSignal.timeout(
      this.options.timeout * 1000,
    );

    const conversation = new Conversation({
      executable,
      directory: join(workspace, "work"),
      environment: this.environment(mission, config, join(workspace, "tmp")),
      options: this.options,
      mission,
      signal: AbortSignal.any([mission.signal, deadline]),
      deadline,
    });

    try {
      await conversation.solve();
    } finally {
      // The run made this directory itself; what OpenCode left in it goes with it.
      await rm(workspace, {
        recursive: true,
        force: true,
        maxRetries: 5,
        retryDelay: 200,
      }).catch(() => undefined);
    }
  }

  private executable(): string {
    const command: string =
      process.env.OPENCODE_EXECUTABLE ?? this.options.executable;
    const executable: string | undefined = locate(command, this.context.root);
    if (!executable) {
      throw new ConfigError(
        `OpenCode was not found as "${command}". Install it (https://opencode.ai), or name its executable in OPENCODE_EXECUTABLE or in the conductor's "executable" option`,
      );
    }
    return executable;
  }

  private config(): string {
    const config: string = resolve(this.context.root, this.options.config);
    if (!statSync(config, { throwIfNoEntry: false })?.isDirectory()) {
      throw new ConfigError(
        `The OpenCode configuration directory ${config} does not exist`,
      );
    }
    return config;
  }

  /** A fresh directory with a place to work in and a place for temporary files. */
  private async workspace(): Promise<string> {
    const base: string =
      this.options.workspace === null
        ? ((windows ? process.env.PUBLIC : undefined) ?? tmpdir())
        : resolve(this.context.root, this.options.workspace);
    await mkdir(base, { recursive: true });
    const workspace: string = await mkdtemp(join(base, "arc3-"));
    await mkdir(join(workspace, "work"));
    await mkdir(join(workspace, "tmp"));
    return workspace;
  }

  /**
   * The environment OpenCode starts with: the system's variables, the ones
   * the options hand on, and what points OpenCode at this run.
   */
  private environment(
    { endpoint }: Mission,
    config: string,
    temporary: string,
  ): NodeJS.ProcessEnv {
    const { home, settings } = this.options;
    const inherited = new Set<string>(
      [...SYSTEM_VARIABLES, ...this.options.environment].map((name: string) =>
        name.toUpperCase(),
      ),
    );
    // Windows reads variable names without regard to case, so each is kept once.
    const key = (name: string): string => (windows ? name.toUpperCase() : name);
    const variables = new Map<string, [string, string]>();

    for (const [name, value] of Object.entries(process.env)) {
      if (value !== undefined && inherited.has(name.toUpperCase())) {
        variables.set(key(name), [name, value]);
      }
    }

    const directory: string | undefined =
      home === null ? undefined : resolve(this.context.root, home);
    const own: Record<string, string> = {
      ...settings,
      OPENCODE_CONFIG_DIR: config,
      // Neither the working directory nor Claude Code's files configure the agent.
      OPENCODE_DISABLE_PROJECT_CONFIG: "1",
      OPENCODE_DISABLE_CLAUDE_CODE: "1",
      ARC_WORKBENCH_URL: endpoint.url,
      ARC_WORKBENCH_TOKEN: endpoint.token,
      // OpenCode tells the model its temporary directory as well.
      TEMP: temporary,
      TMP: temporary,
      TMPDIR: temporary,
      ...(directory === undefined
        ? {}
        : {
            XDG_DATA_HOME: join(directory, "data"),
            XDG_CONFIG_HOME: join(directory, "config"),
            XDG_CACHE_HOME: join(directory, "cache"),
            XDG_STATE_HOME: join(directory, "state"),
          }),
    };
    for (const [name, value] of Object.entries(own)) {
      variables.set(key(name), [name, value]);
    }

    return Object.fromEntries(variables.values());
  }
}

/** One OpenCode session: the task, and the reminders that follow it. */
class Conversation {
  /** OpenCode's ID of the session, known once its first event arrives. */
  private session: string | undefined;
  /** How many messages the agent has received. */
  private turns = 0;

  constructor(private readonly setup: Setup) {}

  /**
   * Gives the agent the task and, as long as it stops without a prediction,
   * a reminder. Only that outcome earns another turn: a failed or stopped
   * run ends the conversation.
   */
  @retry<Conversation>({
    attempts: (conversation) => conversation.setup.options.turns,
    when: (error) => error instanceof Unfinished,
    onRetry: (conversation) => {
      conversation.setup.mission.observe({
        type: "unfinished",
        turn_number: conversation.turns,
      });
    },
  })
  async solve(): Promise<void> {
    const { mission } = this.setup;
    this.turns += 1;
    mission.observe({ type: "turn", turn_number: this.turns });

    await this.say(
      this.turns === 1
        ? { operation: "solve", puzzle_id: mission.puzzle_id }
        : {
            operation: "continue",
            reason: "prediction_not_submitted",
            status: mission.status(),
          },
    );

    if (!mission.finished()) {
      throw new Unfinished(this.turns);
    }
  }

  /** Sends one message, as one JSON document, and follows the agent until it stops. */
  private async say(message: object): Promise<void> {
    const { executable, directory, environment, options, signal } = this.setup;
    if (signal.aborted) {
      throw this.stopped();
    }
    if (this.session !== undefined && !/^[\w-]+$/.test(this.session)) {
      throw new AgentError(
        `OpenCode named its session ${JSON.stringify(this.session)}, which cannot be passed back to it`,
      );
    }

    const script: boolean = isScript(executable);
    const child: ChildProcess = spawn(
      script ? `"${executable}"` : executable,
      [
        "run",
        "--standalone",
        "--agent",
        options.agent,
        "--model",
        options.model,
        "--format",
        "json",
        "--archived",
        "--title",
        title,
        ...(this.session === undefined ? [] : ["--session", this.session]),
      ],
      {
        cwd: directory,
        env: environment,
        // Windows runs a command script through its interpreter. Every
        // argument above is a plain word, so the interpreter reads it as is.
        shell: script,
        stdio: ["pipe", "pipe", "pipe"],
        windowsHide: true,
      },
    );
    const { stdin, stdout, stderr } = child;
    if (!stdin || !stdout || !stderr) {
      throw new AgentError("OpenCode started without its input and output");
    }

    const stop = (): void => {
      terminate(child);
    };
    signal.addEventListener("abort", stop, { once: true });

    let reported: string | undefined;
    let errorOutput = "";
    stderr.setEncoding("utf8").on("data", (chunk: string) => {
      errorOutput = (errorOutput + chunk).slice(-errorOutputLimit);
    });
    // A child that ends early closes its input before the message is written.
    stdin.on("error", () => undefined);
    stdin.end(JSON.stringify(message));

    const exited = once(child, "close") as Promise<[number | null]>;
    // Awaited below; until then a failed start must not go unhandled.
    exited.catch(() => undefined);

    try {
      for await (const line of createInterface({ input: stdout })) {
        const reading: Reading | undefined = read(line);
        if (reading) {
          this.named(reading.session);
          reported = this.follow(reading) ?? reported;
        }
      }

      const [status] = await exited.catch((error: unknown) => {
        throw new AgentError(
          `OpenCode could not be started: ${messageOf(error)}`,
          { cause: error },
        );
      });
      if (signal.aborted) {
        throw this.stopped();
      }
      if (status !== 0) {
        throw new AgentError(
          `OpenCode failed with exit status ${String(status)}: ${reported ?? (errorOutput.trim() || "it reported no error")}`,
        );
      }
    } finally {
      signal.removeEventListener("abort", stop);
    }
  }

  /** Keeps the session's ID, which a later turn continues, once OpenCode tells it. */
  private named(session: string | undefined): void {
    if (session !== undefined && this.session === undefined) {
      this.session = session;
      this.setup.mission.observe({ type: "session", session });
    }
  }

  /** Hands an event on to the mission; returns the message of an error event. */
  private follow({ signal }: Reading): string | undefined {
    const { mission } = this.setup;
    switch (signal?.kind) {
      case "remark":
        mission.observe({ type: "remark", text: signal.text });
        return undefined;
      case "usage":
        mission.observe({ type: "usage", usage: signal.usage });
        return undefined;
      case "tool_failed":
        mission.observe({
          type: "tool_failed",
          tool: signal.tool,
          error: signal.error,
        });
        return undefined;
      case "retrying":
        mission.observe({
          type: "retrying",
          attempt: signal.attempt,
          error: signal.error,
        });
        return undefined;
      case "error":
        return signal.message;
      case undefined:
        return undefined;
    }
  }

  private stopped(): AgentError {
    const { deadline, options } = this.setup;
    return new AgentError(
      deadline.aborted
        ? `The agent did not finish within ${options.timeout} seconds`
        : "The run was stopped before the agent finished",
    );
  }
}

function terminate(child: ChildProcess): void {
  if (child.exitCode !== null || child.pid === undefined) {
    return;
  }
  if (windows) {
    // Ends the process with everything it started, which `kill` would not.
    spawn("taskkill", ["/pid", String(child.pid), "/T", "/F"], {
      stdio: "ignore",
      windowsHide: true,
    }).on("error", () => child.kill());
  } else {
    child.kill("SIGTERM");
  }
}
