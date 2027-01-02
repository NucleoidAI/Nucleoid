import type {
  PuzzleDetail,
  PuzzleSet,
  PuzzleSummary,
  Refused,
  RunState,
  Step,
  Trace,
} from "../src/model.ts";
import { Finder } from "./finder.ts";
import { goHome, openSpace } from "./orbit.ts";
import { definePalette } from "./palette.ts";
import { ProgressView } from "./progress.ts";
import { PuzzleView } from "./puzzle.ts";
import { TerminalView } from "./terminal.ts";

type Mode = "modern" | "terminal";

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
const modeKey = "arc-mode";
const motionKey = "arc-motion";
const searchKey = "/";

const titles: Readonly<Record<Mode, string>> = {
  modern: "Run",
  terminal: "Terminal",
};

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

function takesText(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    (target instanceof HTMLElement && target.isContentEditable)
  );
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

function shortName(model: string): string {
  return model.slice(model.lastIndexOf("/") + 1);
}

function resultOf(state: RunState, trace: Trace | undefined): Outcome {
  const outcome: Outcome = outcomeOf(state);
  if (state.status !== "finished" || state.stopped) {
    return outcome;
  }
  const difference: number | undefined =
    trace?.outcome?.difference ?? (state.exit_code === 0 ? 0 : undefined);
  if (difference === undefined) {
    return { ...outcome, text: "Failed" };
  }
  return difference === 0
    ? { ...outcome, kind: "good", text: "Exact match" }
    : {
        ...outcome,
        kind: "bad",
        text: plural(difference, "cell differs", "cells differ"),
      };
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
const modes = byId("modes", HTMLElement);
const motionButton = byId("motion", HTMLButtonElement);
const levelButton = byId("level", HTMLButtonElement);
const paneTitle = byId("terminal-title", HTMLElement);
const runFacts = byId("run-facts", HTMLElement);

const finder = new Finder(byId("finder", HTMLElement));
const view = new PuzzleView(
  byId("view", HTMLElement),
  byId("tabs", HTMLElement),
);
const terminal = new TerminalView(byId("term", HTMLElement));
const progress = new ProgressView(byId("progress", HTMLElement));

const linked: boolean = puzzleId.test(location.hash.slice(1));

const wanted = new Set<PuzzleSet>(["training"]);

let selected: string | undefined;
let shown: PuzzleDetail | undefined;
let placed = false;
let run: RunState = idle;
let asked = 0;
let lastRun: string | null | undefined;
let noticeTimer: number | undefined;
let record: Trace | undefined;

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

async function choose(id: string): Promise<void> {
  asked += 1;
  const mine: number = asked;
  const detail: PuzzleDetail = await ask<PuzzleDetail>(`/api/puzzles/${id}`);
  if (mine !== asked) {
    return;
  }
  const roles = (role: string): number =>
    detail.pairs.filter((pair) => pair.role === role).length;
  selected = id;
  shown = detail;
  finder.select(id);
  if (!placed) {
    placed = true;
    finder.browse(detail.set);
  }
  puzzleName.textContent = id;
  puzzleFacts.textContent = [
    ...(detail.set === "evaluation" ? ["evaluation"] : []),
    `${roles("train")} train`,
    `${roles("test")} test`,
    ...(roles("case") > 0
      ? [plural(roles("case"), "use case", "use cases")]
      : []),
    ...(detail.model === null ? ["no dataset"] : []),
  ].join(" · ");
  history.replaceState(null, "", `#${id}`);
  view.show(detail);
  controls();
}

function visit(id: string): void {
  choose(id).catch((error: unknown) => {
    failed(error);
    if (selected !== undefined) {
      history.replaceState(null, "", `#${selected}`);
    }
  });
}

async function load(set: PuzzleSet): Promise<PuzzleSummary[]> {
  const puzzles: PuzzleSummary[] = await ask<PuzzleSummary[]>(
    `/api/puzzles?set=${set}`,
  );
  finder.set(set, puzzles);
  return puzzles;
}

async function refresh(): Promise<void> {
  const lists: PuzzleSummary[][] = await Promise.all([...wanted].map(load));
  if (selected !== undefined) {
    const listed: PuzzleSummary | undefined = lists
      .flat()
      .find(({ id }) => id === selected);
    if (listed && shown && listed.solved !== (shown.model !== null)) {
      await choose(selected);
    }
    return;
  }
  const candidates: string[] = [
    location.hash.slice(1),
    run.puzzle_id ?? "",
    lists.flat()[0]?.id ?? "",
  ].filter((id: string) => puzzleId.test(id));
  for (const id of candidates) {
    try {
      await choose(id);
      return;
    } catch (error) {
      failed(error);
    }
  }
  puzzleName.textContent = "No puzzle";
  puzzleFacts.textContent = "";
  view.show(undefined);
  controls();
}

function tick(): void {
  timer.textContent = elapsed(run);
  progress.tick();
}

function facts(): void {
  const model: string | null = record?.model ?? null;
  runFacts.textContent = [
    run.puzzle_id ?? "",
    model === null ? "" : shortName(model),
  ]
    .filter((part: string) => part !== "")
    .join(" · ");
  runFacts.title = model ?? "";
}

function currentMode(): Mode {
  return document.documentElement.dataset.mode === "terminal"
    ? "terminal"
    : "modern";
}

function setMotion(on: boolean): void {
  document.documentElement.dataset.motion = on ? "on" : "off";
  try {
    localStorage.setItem(motionKey, on ? "on" : "off");
  } catch {
    say("The browser does not keep the chosen motion");
  }
  motionButton.setAttribute("aria-pressed", String(on));
  motionButton.title = on
    ? "Animation is on. Press to switch it off."
    : "Animation is off. Press to switch it on.";
}

function setMode(mode: Mode): void {
  document.documentElement.dataset.mode = mode;
  try {
    localStorage.setItem(modeKey, mode);
  } catch {
    say("The browser does not keep the chosen interface");
  }
  for (const button of modes.querySelectorAll<HTMLButtonElement>("button")) {
    const chosen: boolean = button.dataset.mode === mode;
    button.setAttribute("aria-checked", String(chosen));
    button.tabIndex = chosen ? 0 : -1;
  }
  paneTitle.textContent = titles[mode];
  apply(run);
  terminal.fit();
}

function apply(state: RunState): void {
  run = state;
  const outcome: Outcome =
    currentMode() === "modern" ? resultOf(state, record) : outcomeOf(state);
  status.textContent = outcome.text;
  status.title = outcome.hint;
  status.dataset.kind = outcome.kind;
  command.textContent = state.command === null ? "" : `$ ${state.command}`;
  command.title = state.command ?? "";
  stopButton.hidden = state.status !== "running";
  stopButton.disabled = state.stopped;
  hint.hidden = state.status !== "idle";
  finder.mark(
    state.status === "running" ? (state.puzzle_id ?? undefined) : undefined,
  );
  document.title =
    state.puzzle_id === null
      ? title
      : `${outcome.text} · ${state.puzzle_id} · ${title}`;
  facts();
  tick();
  controls();
}

function expand(wide: boolean): void {
  main.classList.toggle("wide", wide);
  expandButton.setAttribute("aria-pressed", String(wide));
  expandButton.textContent = wide ? "Show puzzle" : "Expand";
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
    record = undefined;
    terminal.reset();
    progress.reset(state);
    apply(state);
    if (state.puzzle_id !== null && (first ? !linked : fresh)) {
      visit(state.puzzle_id);
    }
  });
  source.addEventListener("output", (event: MessageEvent<string>) => {
    terminal.write(JSON.parse(event.data) as string);
  });
  source.addEventListener("trace", (event: MessageEvent<string>) => {
    record = JSON.parse(event.data) as Trace;
    facts();
    progress.trace(record);
  });
  source.addEventListener("step", (event: MessageEvent<string>) => {
    progress.step(JSON.parse(event.data) as Step);
  });
  source.addEventListener("state", (event: MessageEvent<string>) => {
    const state = JSON.parse(event.data) as RunState;
    apply(state);
    progress.state(state);
    if (state.status === "finished") {
      terminal.end();
    }
  });
}

finder.onSelect = (id: string): void => {
  if (main.classList.contains("wide")) {
    expand(false);
  }
  visit(id);
};
finder.onNeed = (set: PuzzleSet): void => {
  if (!wanted.has(set)) {
    wanted.add(set);
    load(set).catch((error: unknown) => {
      wanted.delete(set);
      failed(error);
    });
  }
};
terminal.onFollow = (following: boolean): void => {
  latestButton.hidden = following;
};
progress.onOpen = visit;

motionButton.addEventListener("click", () => {
  setMotion(document.documentElement.dataset.motion === "off");
});
levelButton.addEventListener("click", goHome);
modes.addEventListener("click", (event: MouseEvent) => {
  const button: Element | null =
    event.target instanceof Element ? event.target.closest("button") : null;
  if (button instanceof HTMLButtonElement) {
    setMode(button.dataset.mode === "terminal" ? "terminal" : "modern");
  }
});
modes.addEventListener("keydown", (event: KeyboardEvent) => {
  if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
    const next: Mode = currentMode() === "terminal" ? "modern" : "terminal";
    setMode(next);
    modes.querySelector<HTMLButtonElement>(`[data-mode="${next}"]`)?.focus();
  }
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
  if (
    event.key === searchKey &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.altKey &&
    !takesText(event.target)
  ) {
    event.preventDefault();
    finder.focus();
  }
});
window.addEventListener("hashchange", () => {
  const id: string = location.hash.slice(1);
  if (puzzleId.test(id) && id !== selected) {
    visit(id);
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

setMotion(document.documentElement.dataset.motion !== "off");
setMode(currentMode());
openSpace(byId("space", HTMLCanvasElement), (turned: boolean) => {
  levelButton.hidden = !turned;
});
listen();
refresh().catch(failed);
