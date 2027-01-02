import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import { fileURLToPath } from "node:url";
import { Follower, type Followed } from "./follower.ts";
import type { PuzzleSet, RunEvent, RunState, Step, Trace } from "./model.ts";

export type Listener = (event: RunEvent) => void;

export type Launcher = (puzzle_id: string, set: PuzzleSet) => Launch;

export interface Launch {
  command: string;
  args: readonly string[];
  cwd: string;
  display: string;
  journal: string | null;
}

export class Busy extends Error {
  constructor(puzzle_id: string | null) {
    super(`A run of ${puzzle_id ?? "a puzzle"} is under way`);
    this.name = "Busy";
  }
}

const relay: string = fileURLToPath(new URL("./relay.ts", import.meta.url));
const windows: boolean = process.platform === "win32";
const replayLimit: number = 32 * 1024 * 1024;
const patience = 3000;

const idle: RunState = {
  status: "idle",
  puzzle_id: null,
  command: null,
  started_at: null,
  ended_at: null,
  exit_code: null,
  stopped: false,
};

function environment(): NodeJS.ProcessEnv {
  const {
    NO_COLOR: _plain,
    NODE_DISABLE_COLORS: _disabled,
    ...inherited
  } = process.env;
  return { ...inherited, FORCE_COLOR: "1" };
}

function signal(pid: number, name: NodeJS.Signals): void {
  try {
    process.kill(-pid, name);
  } catch {
    return;
  }
}

function terminate(pid: number, now: boolean): void {
  if (windows) {
    spawnSync("taskkill", ["/pid", String(pid), "/T", "/F"], {
      stdio: "ignore",
      windowsHide: true,
    });
    return;
  }
  signal(pid, now ? "SIGKILL" : "SIGTERM");
}

export class Runner {
  private readonly launch: Launcher;
  private readonly listeners = new Set<Listener>();
  private child: ChildProcess | undefined;
  private follower: Follower | undefined;
  private chunks: string[] = [];
  private size = 0;
  private trace: Trace | undefined;
  private steps: Step[] = [];
  private current: RunState = idle;

  constructor(launch: Launcher) {
    this.launch = launch;
  }

  get state(): RunState {
    return this.current;
  }

  subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    listener({ type: "reset", state: this.current });
    for (const text of this.chunks) {
      listener({ type: "output", text });
    }
    if (this.trace) {
      listener({ type: "trace", trace: this.trace });
    }
    for (const step of this.steps) {
      listener({ type: "step", step });
    }
    listener({ type: "state", state: this.current });
    return () => {
      this.listeners.delete(listener);
    };
  }

  start(puzzle_id: string, set: PuzzleSet): RunState {
    if (this.child) {
      throw new Busy(this.current.puzzle_id);
    }
    const { command, args, cwd, display, journal } = this.launch(
      puzzle_id,
      set,
    );
    const since: number = Date.now();
    this.chunks = [];
    this.size = 0;
    this.trace = undefined;
    this.steps = [];
    this.current = {
      ...idle,
      status: "running",
      puzzle_id,
      command: display,
      started_at: new Date(since).toISOString(),
    };

    const child = spawn(process.execPath, [relay, command, ...args], {
      cwd,
      env: environment(),
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
      detached: !windows,
    });
    this.child = child;
    for (const stream of [child.stdout, child.stderr]) {
      stream.setEncoding("utf8");
      stream.on("data", (text: string) => {
        this.append(text);
      });
    }
    child.on("error", (error: Error) => {
      this.append(`Could not start the run: ${error.message}\n`);
      this.finish(child, null);
    });
    child.on("close", (code: number | null) => {
      this.finish(child, code);
    });

    this.emit({ type: "reset", state: this.current });
    if (journal !== null) {
      this.follower = new Follower(journal, since, (event: Followed) => {
        this.follow(event);
      });
      this.follower.start();
    }
    return this.current;
  }

  stop(): boolean {
    const child: ChildProcess | undefined = this.child;
    if (child?.pid === undefined) {
      return false;
    }
    const { pid } = child;
    this.current = { ...this.current, stopped: true };
    this.emit({ type: "state", state: this.current });
    terminate(pid, false);
    if (!windows) {
      setTimeout(() => {
        if (this.child === child) {
          signal(pid, "SIGKILL");
        }
      }, patience).unref();
    }
    return true;
  }

  close(): void {
    this.follower?.close();
    const pid: number | undefined = this.child?.pid;
    if (pid !== undefined) {
      terminate(pid, true);
    }
  }

  private append(text: string): void {
    this.chunks.push(text);
    this.size += text.length;
    while (this.size > replayLimit && this.chunks.length > 1) {
      this.size -= this.chunks.shift()?.length ?? 0;
    }
    this.emit({ type: "output", text });
  }

  private follow(event: Followed): void {
    if (event.type === "trace") {
      this.trace = event.trace;
    } else {
      this.steps.push(event.step);
    }
    this.emit(event);
  }

  private finish(child: ChildProcess, code: number | null): void {
    if (this.child !== child) {
      return;
    }
    this.child = undefined;
    this.follower?.finish();
    this.follower = undefined;
    this.current = {
      ...this.current,
      status: "finished",
      ended_at: new Date().toISOString(),
      exit_code: code,
    };
    this.emit({ type: "state", state: this.current });
  }

  private emit(event: RunEvent): void {
    for (const listener of this.listeners) {
      listener(event);
    }
  }
}
