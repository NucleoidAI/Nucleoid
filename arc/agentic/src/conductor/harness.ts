import { statSync } from "node:fs";
import { mkdir, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import * as z from "zod";
import { retry } from "../core/decorators/index.ts";
import { AgentError, ConfigError } from "../core/errors.ts";
import type {
  AgentEvent,
  AgentIdentity,
  Conductor,
  ConductorContext,
  Mission,
} from "./conductor.ts";
import { HarnessHost } from "./host.ts";

export const defaultModel = "openrouter/qwen/qwen4-35b-a3b";

export const HarnessOptions = z.strictObject({
  agent: z
    .string()
    .regex(/^[A-Za-z0-9_.-]+$/)
    .nullable()
    .default(null),
  model: z
    .string()
    .regex(/^[^\s/#]+\/[^\s#]+$/, {
      error: "The model must be <provider>/<model>",
    })
    .default(defaultModel),
  reasoning: z.boolean().default(false),
  config: z.string().min(1).default("agent"),
  home: z.string().min(1).nullable().default(null),
  workspace: z.string().min(1).nullable().default(null),
  turns: z.int().min(1).default(3),
  timeout: z.number().positive().default(3600),
  environment: z
    .array(z.string().regex(/^[A-Za-z_][A-Za-z0-9_]*$/))
    .default(["OPENROUTER_API_KEY"]),
});

export type HarnessOptions = z.infer<typeof HarnessOptions>;

export interface Harness {
  readonly conductor: string;
  readonly name: string;
  readonly worker: URL;
  readonly reportsUsage: "before_calls" | "after_calls";
  environment(home: string): NodeJS.ProcessEnv;
}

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

class Unfinished extends AgentError {
  static {
    this.prototype.name = "Unfinished";
  }

  constructor(turns: number, stuck: boolean) {
    super(
      `The agent ${stuck ? "went round in circles" : "stopped"} without submitting a prediction after ${turns} ${turns === 1 ? "turn" : "turns"}`,
    );
  }
}

interface Setup {
  readonly open: () => HarnessHost;
  readonly harness: Harness;
  readonly options: HarnessOptions;
  readonly mission: Mission;
  readonly signal: AbortSignal;
  readonly deadline: AbortSignal;
}

function defaultAgent({ loop }: ConductorContext): string {
  return loop ? "solver" : "solver-without-loop";
}

export abstract class HarnessConductor implements Conductor {
  readonly identity: AgentIdentity;

  protected constructor(
    private readonly harness: Harness,
    private readonly context: ConductorContext,
    private readonly options: HarnessOptions,
  ) {
    this.identity = {
      conductor: harness.conductor,
      agent: options.agent ?? defaultAgent(context),
      model: options.model,
      reasoning: options.reasoning,
    };
  }

  async conduct(mission: Mission): Promise<void> {
    const { harness, options } = this;
    const config: string = this.config();
    const home: string = resolve(
      this.context.root,
      options.home ?? `.${harness.conductor}-home`,
    );
    await mkdir(home, { recursive: true });
    const workspace: string = await this.workspace();

    try {
      const open = (): HarnessHost =>
        new HarnessHost(
          harness.name,
          harness.worker,
          {
            config,
            directory: join(workspace, "work"),
            home,
            agent: this.identity.agent,
            model: options.model,
            reasoning: options.reasoning,
          },
          this.environment(mission, home, join(workspace, "tmp")),
          (event: AgentEvent) => {
            mission.observe(event);
          },
        );
      const deadline: AbortSignal = AbortSignal.timeout(options.timeout * 1000);
      const conversation = new Conversation({
        open,
        harness,
        options,
        mission,
        signal: AbortSignal.any([mission.signal, deadline]),
        deadline,
      });

      try {
        await conversation.solve();
      } finally {
        await conversation.close();
      }
    } finally {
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
        `The ${this.harness.name} configuration directory ${config} does not exist`,
      );
    }
    return config;
  }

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

  private environment(
    { endpoint }: Mission,
    home: string,
    temporary: string,
  ): NodeJS.ProcessEnv {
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
      TEMP: temporary,
      TMP: temporary,
      TMPDIR: temporary,
      ...this.harness.environment(home),
    };
  }
}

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

class Conversation {
  private turns = 0;
  private started = false;
  private host: HarnessHost;

  constructor(private readonly setup: Setup) {
    this.host = setup.open();
  }

  @retry<Conversation>({
    attempts: (conversation) => conversation.setup.options.turns,
    when: (error) => error instanceof Unfinished,
    onRetry: async (conversation) => {
      const { mission } = conversation.setup;
      const stuck: boolean = mission.stuck();
      mission.observe({
        type: "unfinished",
        turn_number: conversation.turns,
        stuck,
      });
      if (stuck) {
        await conversation.startOver();
      }
    },
  })
  async solve(): Promise<void> {
    const { mission } = this.setup;
    this.turns += 1;
    mission.observe({ type: "turn", turn_number: this.turns });

    const message = this.started
      ? {
          operation: "continue",
          reason: "prediction_not_submitted",
          status: mission.status(),
        }
      : { operation: "solve", puzzle_id: mission.puzzle_id };
    this.started = true;
    await this.say(message);

    if (!mission.finished()) {
      throw new Unfinished(this.turns, mission.stuck());
    }
  }

  async close(): Promise<void> {
    await this.host.close();
  }

  private async startOver(): Promise<void> {
    await this.host.close();
    await this.setup.mission.restart();
    this.host = this.setup.open();
    this.started = false;
  }

  private async say(message: object): Promise<void> {
    const { host } = this;
    const { harness, mission, signal } = this.setup;
    if (signal.aborted) {
      throw this.stopped();
    }
    const stop = (): void => {
      host.stop();
    };
    signal.addEventListener("abort", stop, { once: true });
    try {
      await Promise.race([
        host.prompt(JSON.stringify(message)),
        mission.whenFinished(),
        mission.whenStuck(),
      ]);
      if (
        harness.reportsUsage === "after_calls" &&
        (mission.finished() || mission.stuck())
      ) {
        await host.whenUsageReported();
      }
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
