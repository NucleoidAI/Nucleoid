import type { RunState, Step, Trace } from "../src/model.ts";
import { detailOf } from "./detail.ts";
import { icon, type IconName } from "./icons.ts";
import { Counter, compact, money, soon, whole } from "./motion.ts";
import { element, plural } from "./parts.ts";
import {
  itemOf,
  outcomeItem,
  remainingText,
  searchItem,
  stages,
  workingText,
  type Item,
  type StageName,
} from "./story.ts";

type StageState =
  "pending" | "active" | "done" | "good" | "bad" | "warn" | "off";

interface StageNode {
  root: HTMLElement;
  note: HTMLElement;
}

interface Entry {
  item: Item;
  node: HTMLElement;
}

type Meters = Record<
  "calls" | "refused" | "turns" | "input" | "output" | "cost",
  Counter
>;

const freshFor = 3000;
const nearEnd = 48;
const leavingFor = 320;
const second = 1000;
const quietFor = 2;
const searchKey = "search";
const outcomeKey = "outcome";

const idle: RunState = {
  status: "idle",
  puzzle_id: null,
  command: null,
  started_at: null,
  ended_at: null,
  exit_code: null,
  stopped: false,
};

function isFresh(at: string): boolean {
  return Date.now() - Date.parse(at) < freshFor;
}

function clock(at: string): string {
  const time: number = Date.parse(at);
  return Number.isNaN(time)
    ? ""
    : new Date(time).toLocaleTimeString([], { hour12: false });
}

function lasting(duration: number | null): string {
  if (duration === null || duration < 1) {
    return "";
  }
  return duration < second
    ? `${Math.round(duration)} ms`
    : `${(duration / second).toFixed(1)} s`;
}

function meter(parent: HTMLElement, name: string): HTMLElement {
  const box: HTMLElement = element("div", "meter");
  const value: HTMLElement = element("span", "meter-value");
  box.append(value, element("span", "meter-name", name));
  parent.append(box);
  return value;
}

export class ProgressView {
  onOpen: (id: string) => void = () => undefined;

  private readonly stageNodes = new Map<StageName, StageNode>();
  private readonly links: HTMLElement[] = [];
  private readonly meters: Meters;
  private readonly costTile: HTMLElement;
  private readonly todo: HTMLElement;
  private readonly todoList: HTMLElement;
  private readonly todoNone: HTMLElement;
  private readonly feed: HTMLElement;
  private readonly head: HTMLElement;
  private readonly list: HTMLElement;
  private readonly tail: HTMLElement;
  private readonly vacant: HTMLElement;
  private readonly working: HTMLElement;
  private readonly workingLine: HTMLElement;
  private readonly workingTime: HTMLElement;
  private readonly follow: HTMLButtonElement;
  private readonly followText: HTMLElement;
  private readonly focus: HTMLElement;
  private readonly focusIcon: HTMLElement;
  private readonly focusTitle: HTMLElement;
  private readonly focusSub: HTMLElement;
  private readonly focusMeta: HTMLElement;
  private readonly focusBody: HTMLElement;
  private readonly paint: () => void;
  private readonly entries = new Map<string, Entry>();
  private readonly chips = new Map<string, HTMLElement>();
  private sequence: Item[] = [];
  private run: RunState = idle;
  private record: Trace | undefined;
  private selected: string | undefined;
  private following = true;
  private tailing = true;
  private lastAt = 0;

  constructor(root: HTMLElement) {
    const track: HTMLElement = element("div", "track");
    for (const [index, stage] of stages.entries()) {
      if (index > 0) {
        const link: HTMLElement = element("span", "stage-link");
        this.links.push(link);
        track.append(link);
      }
      const node: HTMLElement = element("div", "stage");
      node.title = stage.hint;
      const dot: HTMLElement = element("span", "stage-node");
      const done: HTMLElement = element("span", "stage-badge done");
      done.append(icon("check"));
      const failed: HTMLElement = element("span", "stage-badge failed");
      failed.append(icon("cross"));
      dot.append(icon(stage.icon), done, failed);
      const note: HTMLElement = element("span", "stage-note");
      node.append(dot, element("span", "stage-title", stage.title), note);
      this.stageNodes.set(stage.name, { root: node, note });
      track.append(node);
    }

    const meters: HTMLElement = element("div", "meters");
    this.meters = {
      calls: new Counter(meter(meters, "Tool calls"), whole),
      refused: new Counter(meter(meters, "Refused"), whole),
      turns: new Counter(meter(meters, "Turns"), whole),
      input: new Counter(meter(meters, "Input tokens"), compact),
      output: new Counter(meter(meters, "Output tokens"), compact),
      cost: new Counter(meter(meters, "Cost"), money),
    };
    this.costTile =
      meters.querySelector<HTMLElement>(":scope > :last-child") ?? meters;

    this.todo = element("div", "todo");
    this.todoList = element("div", "todo-list");
    this.todoNone = element("span", "todo-none");
    this.todo.append(
      element("span", "todo-name", "Still to do"),
      this.todoList,
      this.todoNone,
    );

    this.feed = element("div", "feed");
    this.feed.tabIndex = 0;
    this.feed.setAttribute("role", "log");
    this.feed.setAttribute("aria-label", "Steps of the run");
    this.head = element("div", "feed-head");
    this.list = element("div", "feed-list");
    this.tail = element("div", "feed-tail");
    this.vacant = element(
      "p",
      "feed-vacant",
      "The steps of a run are listed here as the solver takes them.",
    );
    this.working = element("div", "working");
    this.working.hidden = true;
    this.workingLine = element("span", "working-text");
    this.workingTime = element("span", "working-time");
    this.working.append(
      element("span", "working-orb"),
      this.workingLine,
      this.workingTime,
    );
    this.feed.append(
      this.vacant,
      this.head,
      this.list,
      this.tail,
      this.working,
    );
    this.follow = element("button", "button follow");
    this.follow.type = "button";
    this.follow.hidden = true;
    this.followText = element("span", "follow-text", "Follow live");
    this.follow.append(icon("follow"), this.followText);
    const feedBox: HTMLElement = element("div", "feed-box");
    feedBox.append(this.feed, this.follow);

    this.focus = element("section", "focus");
    this.focus.setAttribute("aria-live", "off");
    this.focusIcon = element("span", "focus-icon");
    this.focusTitle = element("h3", "focus-title");
    this.focusSub = element("p", "focus-sub");
    this.focusMeta = element("span", "focus-meta");
    const text: HTMLElement = element("div", "focus-text");
    text.append(this.focusTitle, this.focusSub);
    const focusHead: HTMLElement = element("header", "focus-head");
    focusHead.append(this.focusIcon, text, this.focusMeta);
    this.focusBody = element("div", "focus-body");
    this.focus.append(focusHead, element("span", "focus-beam"), this.focusBody);

    const body: HTMLElement = element("div", "stagebody");
    body.append(feedBox, this.focus);
    root.replaceChildren(track, meters, this.todo, body);

    this.paint = soon(() => {
      this.render();
    });
    this.feed.addEventListener("scroll", () => {
      const { scrollHeight, scrollTop, clientHeight } = this.feed;
      this.tailing = scrollHeight - scrollTop - clientHeight < nearEnd;
    });
    this.feed.addEventListener("keydown", (event: KeyboardEvent) => {
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        this.move(event.key === "ArrowDown" ? 1 : -1);
      }
    });
    this.follow.addEventListener("click", () => {
      this.following = true;
      this.tailing = true;
      this.latest();
      this.scroll();
      this.controls();
    });
    new ResizeObserver(() => {
      this.paint();
    }).observe(this.focusBody);
    this.update();
  }

  reset(state: RunState): void {
    this.run = state;
    this.record = undefined;
    this.entries.clear();
    this.chips.clear();
    this.sequence = [];
    this.selected = undefined;
    this.following = true;
    this.tailing = true;
    this.lastAt = state.started_at === null ? 0 : Date.parse(state.started_at);
    this.head.replaceChildren();
    this.list.replaceChildren();
    this.tail.replaceChildren();
    this.todoList.replaceChildren();
    this.todoNone.textContent = "";
    for (const counter of Object.values(this.meters)) {
      counter.set(0, false);
    }
    this.costTile.title = "";
    this.update();
    this.paint();
  }

  trace(trace: Trace): void {
    const live: boolean = this.live() && isFresh(trace.updated_at);
    this.record = trace;
    this.lastAt = Math.max(this.lastAt, Date.parse(trace.updated_at));
    this.meters.calls.set(trace.calls, live);
    this.meters.turns.set(trace.turns, live);
    this.meters.input.set(trace.usage?.input ?? 0, live);
    this.meters.output.set(trace.usage?.output ?? 0, live);
    const agentCost: number = trace.usage?.cost ?? 0;
    const searchCost: number = trace.search?.cost ?? 0;
    this.meters.cost.set(agentCost + searchCost, live);
    this.costTile.title =
      searchCost > 0
        ? `Agent ${money(agentCost)} + search ${money(searchCost)}`
        : "";
    if (trace.search) {
      this.place(
        searchItem(trace.search, trace.started_at),
        this.head,
        live && !this.entries.has(searchKey),
      );
    }
    this.remaining(trace, live);
    this.conclude();
    this.update();
  }

  step(step: Step): void {
    const item: Item = itemOf(step);
    this.sequence.push(item);
    this.lastAt = Math.max(this.lastAt, Date.parse(step.at) || 0);
    this.place(item, this.list, this.live() && isFresh(step.at));
    this.meters.refused.set(
      this.sequence.filter(({ source }) => {
        return source.type === "step" && source.step.kind === "refused";
      }).length,
      this.live(),
    );
    this.update();
  }

  state(state: RunState): void {
    this.run = state;
    this.conclude();
    this.update();
  }

  tick(): void {
    if (this.run.status !== "running" || this.lastAt === 0) {
      this.workingTime.textContent = "";
      return;
    }
    const quiet: number = Math.floor((Date.now() - this.lastAt) / second);
    this.workingTime.textContent = quiet >= quietFor ? `${quiet} s` : "";
  }

  private live(): boolean {
    return this.run.status === "running";
  }

  private conclude(): void {
    if (this.run.status !== "finished") {
      return;
    }
    const { record, run } = this;
    const failure: string | null =
      record?.error ??
      (record
        ? null
        : "The run left no record to show. The Terminal mode has its output.");
    this.place(
      outcomeItem(
        record?.outcome ?? null,
        failure,
        run.stopped,
        run.ended_at ?? "",
      ),
      this.tail,
      run.ended_at !== null && isFresh(run.ended_at),
    );
  }

  private place(item: Item, slot: HTMLElement, animated: boolean): void {
    const known: Entry | undefined = this.entries.get(item.key);
    const node: HTMLElement = this.build(item);
    if (animated) {
      node.classList.add("enter");
    }
    if (known) {
      known.node.replaceWith(node);
    } else {
      slot.append(node);
    }
    this.entries.set(item.key, { item, node });
    if (this.selected === item.key) {
      node.setAttribute("aria-current", "true");
      this.paint();
    } else if (item.focus && this.following) {
      this.latest();
    }
    this.scroll();
  }

  private build(item: Item): HTMLElement {
    if (item.shape === "divider") {
      return element("div", "step-divider", item.title);
    }
    const node: HTMLButtonElement = element("button", "step");
    node.type = "button";
    node.dataset.shape = item.shape;
    node.dataset.tone = item.tone;
    node.title = item.sub === "" ? item.title : `${item.title} · ${item.sub}`;
    const dot: HTMLElement = element("span", "step-dot");
    dot.append(icon(item.icon));
    const text: HTMLElement = element("span", "step-text");
    text.append(element("span", "step-title", item.title));
    if (item.sub !== "") {
      text.append(element("span", "step-sub", item.sub));
    }
    node.append(dot, text);
    if (item.number !== null) {
      node.append(element("span", "step-meta", `#${item.number}`));
    }
    node.addEventListener("click", () => {
      this.choose(item.key);
    });
    return node;
  }

  private keys(): string[] {
    return [
      ...(this.entries.has(searchKey) ? [searchKey] : []),
      ...this.sequence
        .filter(({ shape }) => shape !== "divider")
        .map(({ key }) => key),
      ...(this.entries.has(outcomeKey) ? [outcomeKey] : []),
    ];
  }

  private newest(): string | undefined {
    return this.keys().findLast(
      (key: string) => this.entries.get(key)?.item.focus === true,
    );
  }

  private latest(): void {
    const key: string | undefined = this.newest();
    if (key !== undefined) {
      this.select(key);
    }
  }

  private choose(key: string): void {
    this.following = key === this.newest();
    this.select(key);
    this.controls();
  }

  private move(by: number): void {
    const keys: string[] = this.keys();
    const at: number =
      this.selected === undefined ? -1 : keys.indexOf(this.selected);
    const next: string | undefined =
      keys[Math.max(0, Math.min(keys.length - 1, at + by))];
    if (next !== undefined) {
      this.choose(next);
      this.entries.get(next)?.node.scrollIntoView({ block: "nearest" });
    }
  }

  private select(key: string): void {
    if (this.selected !== undefined) {
      this.entries.get(this.selected)?.node.removeAttribute("aria-current");
    }
    this.selected = key;
    this.entries.get(key)?.node.setAttribute("aria-current", "true");
    this.paint();
  }

  private scroll(): void {
    if (this.tailing) {
      this.feed.scrollTop = this.feed.scrollHeight;
    }
  }

  private controls(): void {
    const { scrollHeight, scrollTop, clientHeight } = this.feed;
    const atEnd: boolean = scrollHeight - scrollTop - clientHeight < nearEnd;
    this.follow.hidden = this.following || this.entries.size === 0;
    this.followText.textContent = this.live()
      ? "Follow live"
      : "Show the result";
    const covered: boolean = this.feed.classList.toggle(
      "covered",
      !this.follow.hidden,
    );
    if (covered && atEnd) {
      this.feed.scrollTop = this.feed.scrollHeight;
    }
  }

  private remaining(trace: Trace, animated: boolean): void {
    const wanted = new Map<string, boolean>(
      (trace.remaining ?? []).map((item) => [
        remainingText(item),
        item.optional,
      ]),
    );
    for (const [text, chip] of this.chips) {
      if (!wanted.has(text)) {
        this.chips.delete(text);
        if (animated) {
          chip.classList.add("leaving");
          window.setTimeout(() => {
            chip.remove();
          }, leavingFor);
        } else {
          chip.remove();
        }
      }
    }
    for (const [text, optional] of wanted) {
      if (!this.chips.has(text)) {
        const chip: HTMLElement = element("span", "todo-chip", text);
        chip.classList.toggle("optional", optional);
        chip.classList.toggle("enter", animated);
        if (optional) {
          chip.title = "Optional";
        }
        this.chips.set(text, chip);
      }
    }
    const ordered: HTMLElement[] = [...wanted.keys()].flatMap(
      (text: string): HTMLElement[] => {
        const chip: HTMLElement | undefined = this.chips.get(text);
        return chip ? [chip] : [];
      },
    );
    const placed: Element[] = [...this.todoList.children].filter(
      (chip: Element) => !chip.classList.contains("leaving"),
    );
    if (
      ordered.length !== placed.length ||
      ordered.some((chip: HTMLElement, index: number) => placed[index] !== chip)
    ) {
      for (const chip of ordered) {
        if (chip.isConnected) {
          chip.classList.remove("enter");
        }
        this.todoList.append(chip);
      }
    }
    this.todoNone.textContent =
      wanted.size > 0
        ? ""
        : trace.remaining === null
          ? "Not known yet"
          : "Nothing";
  }

  private stageNow(): StageName | null {
    if (this.record?.outcome && this.entries.has(outcomeKey)) {
      return "compare";
    }
    const last: Item | undefined = this.sequence.findLast(
      ({ stage }) => stage !== null,
    );
    return last?.stage ?? (this.entries.has(searchKey) ? "search" : null);
  }

  private stageNote(name: StageName, state: StageState): string {
    const search = this.record?.search;
    const outcome = this.record?.outcome;
    switch (name) {
      case "search":
        if (!search) {
          return state === "off" ? "Off" : "";
        }
        return search.error !== null
          ? "Failed"
          : search.related === null
            ? "Searching"
            : `${search.related.length} related`;
      case "compare":
        if (!outcome || state === "pending") {
          return "";
        }
        return outcome.difference === 0
          ? "Exact match"
          : `${outcome.difference} differ`;
      default: {
        const count: number = this.sequence.filter(
          ({ stage }) => stage === name,
        ).length;
        return count === 0 ? "" : plural(count, "step", "steps");
      }
    }
  }

  private update(): void {
    const { run, record } = this;
    const finished: boolean = run.status === "finished";
    const now: StageName | null = this.stageNow();
    const at: number = stages.findIndex(({ name }) => name === now);
    for (const [index, { name }] of stages.entries()) {
      const node: StageNode | undefined = this.stageNodes.get(name);
      if (!node) {
        continue;
      }
      let state: StageState = "pending";
      if (name === "search" && !record?.search && at > 0) {
        state = "off";
      } else if (index < at) {
        state = "done";
      } else if (index === at) {
        if (name === "compare") {
          state = record?.outcome?.difference === 0 ? "good" : "bad";
        } else if (!finished) {
          state = "active";
        } else {
          state = run.stopped ? "warn" : "bad";
        }
      }
      node.root.dataset.state = state;
      node.note.textContent = this.stageNote(name, state);
      const link: HTMLElement | undefined = this.links[index - 1];
      if (link) {
        link.dataset.state =
          index <= at ? (index === at && !finished ? "flowing" : "done") : "";
      }
    }

    this.working.hidden = run.status !== "running";
    this.vacant.hidden = run.status === "running" || this.entries.size > 0;
    this.todo.classList.toggle("vacant", record === undefined);
    this.workingLine.textContent = run.stopped
      ? "Stopping the run"
      : record
        ? workingText(record)
        : "Starting the solver";
    this.focus.dataset.live = String(run.status === "running");
    this.tick();
    this.controls();
    if (this.selected === undefined) {
      this.paint();
    }
    this.scroll();
  }

  private render(): void {
    const entry: Entry | undefined =
      this.selected === undefined ? undefined : this.entries.get(this.selected);
    const sheet: HTMLElement = element("div", "focus-sheet");
    if (!entry) {
      const running: boolean = this.run.status === "running";
      this.show(
        running ? "play" : "info",
        running ? "The run has started" : "No run yet",
        running
          ? "Its steps appear here as the solver takes them"
          : "Choose a puzzle and press Run",
        "",
        "quiet",
      );
      sheet.classList.add("vacant");
      sheet.append(
        element("div", running ? "scan" : "idle-mark"),
        element(
          "p",
          "trace-note",
          running
            ? "Starting the solver."
            : "Each run shows its stages, its steps and the grids it works on.",
        ),
      );
      this.focusBody.replaceChildren(sheet);
      return;
    }
    const { item } = entry;
    const compared: boolean =
      item.source.type === "outcome" && item.source.outcome !== null;
    this.show(
      item.icon,
      item.shape === "note"
        ? "The agent says"
        : compared
          ? "Compare"
          : item.title,
      compared ? "Expected and predicted canvases" : item.sub,
      [
        item.number === null ? "" : `Call ${item.number}`,
        lasting(item.duration),
        clock(item.at),
      ]
        .filter((part: string) => part !== "")
        .join(" · "),
      item.tone,
    );
    this.focusBody.replaceChildren(sheet);
    const style: CSSStyleDeclaration = getComputedStyle(sheet);
    const width: number =
      sheet.clientWidth -
      parseFloat(style.paddingLeft) -
      parseFloat(style.paddingRight);
    const height: number =
      sheet.clientHeight -
      parseFloat(style.paddingTop) -
      parseFloat(style.paddingBottom);
    sheet.append(
      ...detailOf(
        item.source,
        this.record,
        { width, height },
        {
          open: (id: string): void => {
            this.onOpen(id);
          },
        },
      ),
    );
  }

  private show(
    name: IconName,
    title: string,
    sub: string,
    meta: string,
    tone: string,
  ): void {
    this.focusIcon.replaceChildren(icon(name));
    this.focusIcon.dataset.tone = tone;
    this.focusTitle.textContent = title;
    this.focusSub.textContent = sub;
    this.focusSub.hidden = sub === "";
    this.focusMeta.textContent = meta;
  }
}
