import type {
  PuzzleDetail,
  PuzzleSummary,
  Refused,
  RunState,
} from "../src/model.ts";
import { sizeText } from "./grids.ts";
import { Mosaic } from "./mosaic.ts";
import { definePalette } from "./palette.ts";
import { PuzzleView } from "./puzzle.ts";
import { TerminalView } from "./terminal.ts";

interface Outcome {
  kind: "idle" | "running" | "good" | "bad" | "stopped";
  text: string;
  hint: string;
}

const title = "Nucleoid ARC";
const refreshEvery = 60000;
const noticeFor = 6000;
const second = 1000;
const puzzleId = /^[0-9a-f]{8}$/;

const idle: RunState = {
  status: "idle",
  puzzle_id: null,
  command: null,
  started_at: null,
  ended_at: null,
  exit_code: null,
  stopped: false,
};

function byId<T extends HTMLElement>(id: string, type: new () => T): T {
  const node: HTMLElement | null = document.getElementById(id);
  if (!(node instanceof type)) {
    throw new Error(`The page lacks #${id}`);
  }
  return node;
}

function isRefused(value: unknown): value is Refused {
  return (
    typeof value === "object" &&
    value !== null &&
    "message" in value &&
    typeof value.message === "string"
  );
}

async function ask<T>(path: string, body?: unknown): Promise<T> {
  const response: Response = await fetch(
    path,
    body === undefined
      ? {}
      : {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(body),
        },
  );
  const data: unknown = await response.json();
  if (!response.ok) {
    throw new Error(
      isRefused(data)
        ? data.message
        : `The website answered ${response.status}`,
    );
  }
  return data as T;
}

function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

function elapsed({ started_at, ended_at }: RunState): string {
  if (started_at === null) {
    return "";
  }
  const until: number = ended_at === null ? Date.now() : Date.parse(ended_at);
  const seconds: number = Math.max(
    0,
    Math.floor((until - Date.parse(started_at)) / second),
  );
  const parts: number[] = [
    Math.floor(seconds / 3600),
    Math.floor(seconds / 60) % 60,
    seconds % 60,
  ];
  return (parts[0] === 0 ? parts.slice(1) : parts)
    .map((part: number, index: number) =>
      index === 0 ? String(part) : String(part).padStart(2, "0"),
    )
    .join(":");
}

function outcomeOf({ status, stopped, exit_code }: RunState): Outcome {
  if (status === "idle") {
    return { kind: "idle", text: "No run", hint: "" };
  }
  if (status === "running") {
    return {
      kind: "running",
      text: stopped ? "Stopping" : "Running",
      hint: "",
    };
  }
  if (stopped) {
    return { kind: "stopped", text: "Stopped", hint: "The run was stopped" };
  }
  if (exit_code === null) {
    return {
      kind: "bad",
      text: "Ended",
      hint: "The run ended without an exit status",
    };
  }
  return exit_code === 0
    ? {
        kind: "good",
        text: "Exit 0",
        hint: "The solver ends with 0 for an exact match",
      }
    : {
        kind: "bad",
        text: `Exit ${exit_code}`,
        hint: "The solver ends with the number of cells that differ, up to 255, and with 1 for a failed run",
      };
}

definePalette(document.documentElement);

const main = byId("main", HTMLElement);
const count = byId("count", HTMLElement);
const filter = byId("filter", HTMLInputElement);
const pointed = byId("pointed", HTMLElement);
const puzzleName = byId("puzzle-id", HTMLElement);
const puzzleFacts = byId("puzzle-facts", HTMLElement);
const runButton = byId("run", HTMLButtonElement);
const command = byId("command", HTMLElement);
const status = byId("status", HTMLElement);
const timer = byId("timer", HTMLElement);
const stopButton = byId("stop", HTMLButtonElement);
const expandButton = byId("expand", HTMLButtonElement);
const latestButton = byId("latest", HTMLButtonElement);
const hint = byId("hint", HTMLElement);
const notice = byId("notice", HTMLElement);
const link = byId("link", HTMLElement);

const mosaic = new Mosaic(byId("mosaic", HTMLElement));
const view = new PuzzleView(
  byId("view", HTMLElement),
  byId("tabs", HTMLElement),
);
const terminal = new TerminalView(byId("term", HTMLElement));

const linked: boolean = puzzleId.test(location.hash.slice(1));

let puzzles: PuzzleSummary[] = [];
let selected: string | undefined;
let run: RunState = idle;
let asked = 0;
let lastRun: string | null | undefined;
let noticeTimer: number | undefined;

function say(message: string): void {
  notice.textContent = message;
  notice.hidden = false;
  window.clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(() => {
    notice.hidden = true;
  }, noticeFor);
}

function failed(error: unknown): void {
  say(error instanceof Error ? error.message : String(error));
}

function point(puzzle: PuzzleSummary | undefined): void {
  const shown: PuzzleSummary | undefined =
    puzzle ?? puzzles.find(({ id }) => id === selected);
  pointed.textContent = shown
    ? `${shown.id} · ${plural(shown.pairs, "pair", "pairs")} · first input ${sizeText(shown.cover)}`
    : "";
}

function controls(): void {
  const running: boolean = run.status === "running";
  runButton.disabled = running || selected === undefined;
  runButton.textContent =
    running && run.puzzle_id === selected ? "Running" : "Run";
  runButton.title = running
    ? `A run of ${run.puzzle_id ?? "a puzzle"} is under way, and one runs at a time`
    : selected === undefined
      ? ""
      : `Run the solver on ${selected}`;
}

function tally(): void {
  count.textContent =
    mosaic.count === puzzles.length
      ? String(puzzles.length)
      : `${mosaic.count} of ${puzzles.length}`;
}

async function choose(id: string): Promise<void> {
  if (!puzzles.some((puzzle) => puzzle.id === id)) {
    return;
  }
  selected = id;
  asked += 1;
  const mine: number = asked;
  mosaic.select(id);
  point(undefined);
  controls();
  puzzleName.textContent = id;
  history.replaceState(null, "", `#${id}`);
  const detail: PuzzleDetail = await ask<PuzzleDetail>(`/api/puzzles/${id}`);
  if (mine !== asked) {
    return;
  }
  const roles = (role: string): number =>
    detail.pairs.filter((pair) => pair.role === role).length;
  puzzleFacts.textContent = [
    `${roles("train")} train`,
    `${roles("test")} test`,
    ...(roles("case") > 0
      ? [plural(roles("case"), "use case", "use cases")]
      : []),
  ].join(" · ");
  view.show(detail);
}

async function refresh(): Promise<void> {
  puzzles = await ask<PuzzleSummary[]>("/api/puzzles");
  mosaic.set(puzzles);
  tally();
  if (selected !== undefined && puzzles.some(({ id }) => id === selected)) {
    return;
  }
  const known = new Set<string>(puzzles.map(({ id }) => id));
  const first: string | undefined = [
    location.hash.slice(1),
    run.puzzle_id ?? "",
    puzzles[0]?.id ?? "",
  ].find((id: string) => known.has(id));
  if (first === undefined) {
    selected = undefined;
    puzzleName.textContent = "No puzzle";
    puzzleFacts.textContent = "";
    view.show(undefined);
    controls();
    return;
  }
  await choose(first);
}

function tick(): void {
  timer.textContent = elapsed(run);
}

function apply(state: RunState): void {
  run = state;
  const outcome: Outcome = outcomeOf(state);
  status.textContent = outcome.text;
  status.title = outcome.hint;
  status.dataset.kind = outcome.kind;
  command.textContent = state.command === null ? "" : `$ ${state.command}`;
  command.title = state.command ?? "";
  stopButton.hidden = state.status !== "running";
  stopButton.disabled = state.stopped;
  hint.hidden = state.status !== "idle";
  mosaic.mark(
    state.status === "running" ? (state.puzzle_id ?? undefined) : undefined,
  );
  document.title =
    state.puzzle_id === null
      ? title
      : `${outcome.text} · ${state.puzzle_id} · ${title}`;
  tick();
  controls();
}

function expand(wide: boolean): void {
  main.classList.toggle("wide", wide);
  expandButton.setAttribute("aria-pressed", String(wide));
  expandButton.textContent = wide ? "Show puzzles" : "Expand";
  terminal.fit();
}

function listen(): void {
  const source = new EventSource("/api/events");
  source.addEventListener("open", () => {
    link.dataset.kind = "live";
    link.textContent = "Live";
  });
  source.addEventListener("error", () => {
    link.dataset.kind = "lost";
    link.textContent = "Reconnecting";
  });
  source.addEventListener("reset", (event: MessageEvent<string>) => {
    const state = JSON.parse(event.data) as RunState;
    const first: boolean = lastRun === undefined;
    const fresh: boolean =
      state.status === "running" && state.started_at !== lastRun;
    lastRun = state.started_at;
    terminal.reset();
    apply(state);
    if (state.puzzle_id !== null && (first ? !linked : fresh)) {
      choose(state.puzzle_id).catch(failed);
    }
  });
  source.addEventListener("output", (event: MessageEvent<string>) => {
    terminal.write(JSON.parse(event.data) as string);
  });
  source.addEventListener("state", (event: MessageEvent<string>) => {
    const state = JSON.parse(event.data) as RunState;
    apply(state);
    if (state.status === "finished") {
      terminal.end();
    }
  });
}

mosaic.onSelect = (id: string): void => {
  choose(id).catch(failed);
};
mosaic.onPoint = point;
terminal.onFollow = (following: boolean): void => {
  latestButton.hidden = following;
};

filter.addEventListener("input", () => {
  mosaic.filter(filter.value);
  tally();
});
runButton.addEventListener("click", () => {
  if (selected !== undefined) {
    ask<RunState>("/api/run", { puzzle_id: selected }).catch(failed);
  }
});
stopButton.addEventListener("click", () => {
  ask<RunState>("/api/run/stop", {}).catch(failed);
});
expandButton.addEventListener("click", () => {
  expand(!main.classList.contains("wide"));
});
latestButton.addEventListener("click", () => {
  terminal.latest();
});
window.addEventListener("keydown", (event: KeyboardEvent) => {
  if (event.key === "Escape" && main.classList.contains("wide")) {
    expand(false);
  }
});
window.addEventListener("hashchange", () => {
  const id: string = location.hash.slice(1);
  if (puzzleId.test(id) && id !== selected) {
    choose(id).catch(failed);
  }
});
window.addEventListener("focus", () => {
  refresh().catch(failed);
});
window.setInterval(() => {
  if (!document.hidden) {
    refresh().catch(failed);
  }
}, refreshEvery);
window.setInterval(() => {
  if (run.status === "running") {
    tick();
  }
}, second);

apply(idle);
listen();
refresh().catch(failed);
