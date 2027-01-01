import { existsSync, readFileSync, watch, type FSWatcher } from "node:fs";
import { basename, dirname } from "node:path";
import { performance } from "node:perf_hooks";
import { readingOf, stepOf, type Reading } from "./journal.ts";
import type { Step, Trace } from "./model.ts";

export type Followed =
  { type: "trace"; trace: Trace } | { type: "step"; step: Step };

const windows: boolean = process.platform === "win32";
const beat = 10;
const lateness = 30;
const settling = 20;
const lookEvery = 250;
const pollEvery = 1000;

class Pulse {
  private last: number = performance.now();
  private late = -Infinity;
  private readonly timer: NodeJS.Timeout;

  constructor() {
    this.timer = setInterval(() => {
      const now: number = performance.now();
      if (now - this.last > lateness) {
        this.late = now;
      }
      this.last = now;
    }, beat);
    this.timer.unref();
  }

  get steady(): boolean {
    const now: number = performance.now();
    return now - this.last <= lateness && now - this.late > settling;
  }

  stop(): void {
    clearInterval(this.timer);
  }
}

function submits(step: Step): boolean {
  return step.kind === "call" && step.display.kind === "submitted";
}

export class Follower {
  private readonly file: string;
  private readonly since: number;
  private readonly emit: (event: Followed) => void;
  private readonly pulse = new Pulse();
  private watcher: FSWatcher | undefined;
  private waiting: NodeJS.Timeout | undefined;
  private polling: NodeJS.Timeout | undefined;
  private noticed = false;
  private closed = false;
  private started: string | undefined;
  private updated: string | undefined;
  private known = 0;
  private quiet = false;

  constructor(file: string, since: number, emit: (event: Followed) => void) {
    this.file = file;
    this.since = since;
    this.emit = emit;
  }

  start(): void {
    this.look();
    if (!windows) {
      this.polling = setInterval(() => {
        this.read();
      }, pollEvery);
    }
  }

  finish(): void {
    if (!this.closed) {
      this.close();
      this.read();
    }
  }

  close(): void {
    this.closed = true;
    this.watcher?.close();
    this.watcher = undefined;
    clearTimeout(this.waiting);
    clearInterval(this.polling);
    this.pulse.stop();
  }

  private look(): void {
    if (this.closed) {
      return;
    }
    const directory: string = dirname(this.file);
    const name: string = basename(this.file);
    const later = (): void => {
      this.watcher?.close();
      this.watcher = undefined;
      clearTimeout(this.waiting);
      this.waiting = setTimeout(() => {
        this.look();
      }, lookEvery);
    };
    if (!existsSync(directory)) {
      later();
      return;
    }
    try {
      this.watcher = watch(
        directory,
        { persistent: false },
        (_change: string, changed: string | null) => {
          if (changed === null || changed === name) {
            this.notice();
          }
        },
      );
      this.watcher.on("error", later);
    } catch {
      later();
      return;
    }
    this.notice();
  }

  private notice(): void {
    if (this.noticed || this.closed) {
      return;
    }
    this.noticed = true;
    setImmediate(() => {
      this.noticed = false;
      if (!this.closed && this.clear()) {
        this.read();
      }
    });
  }

  private clear(): boolean {
    return !windows || (!this.quiet && this.pulse.steady);
  }

  private read(): void {
    let source: string;
    try {
      source = readFileSync(this.file, "utf8");
    } catch {
      return;
    }
    const reading: Reading | undefined = readingOf(source);
    if (!reading) {
      return;
    }
    const { trace, events, calls } = reading;
    if (this.started === undefined) {
      if (Date.parse(trace.started_at) < this.since) {
        return;
      }
      this.started = trace.started_at;
    } else if (trace.started_at !== this.started) {
      return;
    }
    if (trace.updated_at === this.updated && events.length <= this.known) {
      return;
    }
    this.updated = trace.updated_at;
    this.quiet ||= trace.status !== "running";
    this.emit({ type: "trace", trace });
    for (let index = this.known; index < events.length; index += 1) {
      const step: Step | undefined = stepOf(events[index], index, calls);
      if (step) {
        this.quiet ||= submits(step);
        this.emit({ type: "step", step });
      }
    }
    this.known = Math.max(this.known, events.length);
  }
}
