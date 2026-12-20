import { statSync } from "node:fs";
import { mkdir, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import * as z from "zod";
import { retry } from "../core/decorators/index.ts";
import { AgentError, ConfigError } from "../core/errors.ts";
import {
  conductors,
  type AgentEvent,
  type AgentIdentity,
  type Conductor,
  type ConductorContext,
  type Mission,
} from "./conductor.ts";
import { OpenCodeHost, type Ending } from "./opencode-host.ts";

const Options = z.strictObject({
  /** The agent that solves the puzzle: `<config>/agents/<agent>.md`. */
  agent: z
    .string()
    .regex(/^[A-Za-z0-9_.-]+$/)
    .default("solver"),
  /** The model, as OpenCode names it: `<provider>/<model>`, or `<provider>/<model>#<variant>`. */
  model: z
    .string()
    .regex(/^[^\s/#]+\/[^\s#]+(#[^\s#]+)?$/, {
      error: "The model must be <provider>/<model>",
    })
    .default("openrouter/qwen/qwen4-35b-a3b"),
  /**
   * The directory OpenCode reads its configuration and its agents from,
   * from the project directory unless absolute.
   */
  config: z.string().min(1).default("agent"),
  /**
   * Where OpenCode keeps the sessions, data, cache and state of these runs,
   * from the project directory unless absolute. An OpenCode of your own has
   * its home elsewhere, so a run sees none of its logins or sessions.
   */
  home: z.string().min(1).default(".opencode-home"),
  /**
   * The directory under which each run gets a working directory of its own,
   * removed when the run ends. OpenCode tells the model this path, so it
   * should name nothing private. `null` picks the system's shared or
   * temporary directory.
   */
  workspace: z.string().min(1).nullable().default(null),
  /**
   * How many messages the agent may get: the task, then another one each time
   * a turn ends without a prediction.
   */
  turns: z.int().min(1).default(3),
  /**
   * At which time the same call ends the same way the turn ends: refused as
   * before, or carried out without a change to the work. The next turn then
   * starts a fresh session, away from the calls that the model repeats.
   */
  repeats: z.int().min(2).default(3),
  /** How many seconds the agent may take over all its turns. */
  timeout: z.number().positive().default(3600),
  /**
   * The environment variables OpenCode sees besides the system's own.
   * Everything else in this process's environment stays out of its sight.
   */
  environment: z
    .array(z.string().regex(/^[A-Za-z_][A-Za-z0-9_]*$/))
    .default(["OPENROUTER_API_KEY"]),
});

type Options = z.infer<typeof Options>;

/** What OpenCode, and a program it may start, needs to know of the system and the network. */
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
];

const windows: boolean = process.platform === "win32";

/** A turn ended although the puzzle has no prediction yet. */
class Unfinished extends AgentError {
  static {
    this.prototype.name = "Unfinished";
  }

  constructor(turns: number, ending: Ending) {
    const count = `${turns} ${turns === 1 ? "turn" : "turns"}`;
    super(
      ending === "repeated"
        ? `The agent was stopped for repeating a call, without a prediction after ${count}`
        : `The agent stopped without submitting a prediction after ${count}`,
    );
  }
}

/** Everything one conversation with OpenCode runs with. */
interface Setup {
  readonly host: OpenCodeHost;
  readonly options: Options;
  readonly mission: Mission;
  /** Aborted when the mission stops or the time is up. */
  readonly signal: AbortSignal;
  /** Aborted when the time is up. */
  readonly deadline: AbortSignal;
}

/**
 * Lets an OpenCode agent manage the flow. Each turn gives the agent one
 * message, a JSON document, and lasts until the agent stops working with the
 * workbench's tools or repeats a call too often. While the puzzle has
 * no prediction, another turn follows: in the same session, or in a fresh one
 * after a repeated call.
 *
 * OpenCode runs inside this process and yet apart from everything else on
 * the machine: it reads only the configuration directory of this project,
 * keeps its own home, works in an empty directory, and sees only the
 * environment variables it is given.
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
    const { agent, model, repeats, timeout } = this.options;
    const config: string = this.config();
    const home: string = resolve(this.context.root, this.options.home);
    const data: string = join(home, "data");
    await mkdir(join(data, "opencode"), { recursive: true });
    const workspace: string = await this.workspace();

    try {
      const host = new OpenCodeHost(
        {
          config,
          directory: join(workspace, "work"),
          database: join(data, "opencode", "opencode.db"),
          agent,
          model,
          repeats,
        },
        this.environment(mission, home, join(workspace, "tmp")),
        (event: AgentEvent) => {
          mission.observe(event);
        },
      );
      const deadline: AbortSignal = AbortSignal.timeout(timeout * 1000);
      const conversation = new Conversation({
        host,
        options: this.options,
        mission,
        signal: AbortSignal.any([mission.signal, deadline]),
        deadline,
      });

      try {
        await conversation.solve();
      } finally {
        await host.close();
      }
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
    const workspace: string = await mkdtemp(join(base, "arc-"));
    await mkdir(join(workspace, "work"));
    await mkdir(join(workspace, "tmp"));
    return workspace;
  }

  /**
   * The environment OpenCode sees: the system's variables, the ones the
   * options hand on, and what points OpenCode at this run.
   */
  private environment(
    { endpoint }: Mission,
    home: string,
    temporary: string,
  ): NodeJS.ProcessEnv {
    // Windows reads variable names without regard to case, but a thread's own
    // environment does not, so each gets the name that programs look for.
    const nameOf = (name: string): string =>
      windows ? name.toUpperCase() : name;
    const visible = new Set<string>(
      [...SYSTEM_VARIABLES, ...this.options.environment].map((name: string) =>
        name.toUpperCase(),
      ),
    );
    const inherited: NodeJS.ProcessEnv = Object.fromEntries(
      Object.entries(process.env)
        .filter(([name]) => visible.has(name.toUpperCase()))
        .map(([name, value]) => [nameOf(name), value]),
    );

    return {
      ...inherited,
      ...throughProxy(inherited),
      ARC_WORKBENCH_URL: endpoint.url,
      ARC_WORKBENCH_TOKEN: endpoint.token,
      // OpenCode tells the model its temporary directory.
      TEMP: temporary,
      TMP: temporary,
      TMPDIR: temporary,
      XDG_DATA_HOME: join(home, "data"),
      XDG_CONFIG_HOME: join(home, "config"),
      XDG_CACHE_HOME: join(home, "cache"),
      XDG_STATE_HOME: join(home, "state"),
    };
  }
}

/**
 * Node uses a proxy only when it is told to, and then for every address but
 * the ones it is told to reach directly, as the workbench must be.
 */
function throughProxy(environment: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  const value = (name: string): string | undefined =>
    environment[name.toLowerCase()] ?? environment[name];
  if (!value("HTTP_PROXY") && !value("HTTPS_PROXY")) {
    return {};
  }
  const direct: string = [value("NO_PROXY"), "127.0.0.1", "localhost"]
    .filter(Boolean)
    .join(",");
  return { NODE_USE_ENV_PROXY: "1", NO_PROXY: direct, no_proxy: direct };
}

/** What the run says to the agent: the task, and a message for each further turn. */
class Conversation {
  /** How many messages the agent has received. */
  private turns = 0;
  /** How the agent's last turn ended; `undefined` before its first. */
  private ending: Ending | undefined;

  constructor(private readonly setup: Setup) {}

  /**
   * Gives the agent the task and, as long as its turns end without a
   * prediction, another message. Only that outcome earns another turn: a
   * failed or stopped run ends the conversation.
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

    // A model that repeats itself would find the same calls in its session.
    const fresh: boolean = this.ending === "repeated";
    this.ending = await this.say(this.message(), fresh);

    if (!mission.finished()) {
      throw new Unfinished(this.turns, this.ending);
    }
  }

  /** The task, or the work so far and why the agent is told to go on with it. */
  private message(): object {
    const { mission } = this.setup;
    return this.ending === undefined
      ? { operation: "solve", puzzle_id: mission.puzzle_id }
      : {
          operation: "continue",
          reason:
            this.ending === "repeated"
              ? "call_repeated"
              : "prediction_not_submitted",
          status: mission.status(),
        };
  }

  /** Gives the agent one message, as one JSON document, and waits until its turn is over. */
  private async say(message: object, fresh: boolean): Promise<Ending> {
    const { host, signal } = this.setup;
    if (signal.aborted) {
      throw this.stopped();
    }
    const stop = (): void => {
      host.stop();
    };
    signal.addEventListener("abort", stop, { once: true });
    try {
      return await host.prompt(JSON.stringify(message), fresh);
    } catch (error) {
      throw signal.aborted ? this.stopped() : error;
    } finally {
      signal.removeEventListener("abort", stop);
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
