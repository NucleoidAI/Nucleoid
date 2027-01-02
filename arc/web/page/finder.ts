import type { PuzzleSet, PuzzleSummary } from "../src/model.ts";
import { drawGrid, sizeText } from "./grids.ts";
import { icon } from "./icons.ts";
import { element } from "./parts.ts";

type Kind = "all" | "solved";

const sets: readonly PuzzleSet[] = ["training", "evaluation"];
const kinds: readonly Kind[] = ["all", "solved"];
const setNames: Readonly<Record<PuzzleSet, string>> = {
  training: "Training",
  evaluation: "Evaluation",
};
const kindNames: Readonly<Record<Kind, string>> = {
  all: "All",
  solved: "Solved",
};
const listId = "finder-list";
const pageRows = 3;
const margin = 10;
const keysHint = "Arrow keys browse · Enter opens · Esc closes";
const searchHint = "Search puzzles by ID";
const currentHint = "Search or browse puzzles";

class Choice<T extends string> {
  readonly group: HTMLElement;
  onPick: (value: T) => void = () => undefined;

  private readonly values: readonly T[];
  private readonly buttons = new Map<T, HTMLButtonElement>();
  private readonly counts = new Map<T, HTMLElement>();
  private value: T;

  constructor(
    className: string,
    label: string,
    values: readonly T[],
    names: Readonly<Record<T, string>>,
  ) {
    this.values = values;
    this.value = values[0];
    this.group = element("div", className);
    this.group.setAttribute("role", "radiogroup");
    this.group.setAttribute("aria-label", label);
    for (const value of values) {
      const button: HTMLButtonElement = element("button", "choice");
      const count: HTMLElement = element("span", "choice-count");
      button.type = "button";
      button.dataset.value = value;
      button.setAttribute("role", "radio");
      button.append(element("span", "choice-name", names[value]), count);
      button.addEventListener("click", () => {
        this.onPick(value);
      });
      this.buttons.set(value, button);
      this.counts.set(value, count);
      this.group.append(button);
    }
    this.group.addEventListener("keydown", (event: KeyboardEvent) => {
      this.step(event);
    });
    this.show(this.value);
  }

  show(value: T): void {
    this.value = value;
    this.group.dataset.value = value;
    for (const [key, button] of this.buttons) {
      button.setAttribute("aria-checked", String(key === value));
      button.tabIndex = key === value ? 0 : -1;
    }
  }

  count(value: T, count: number | undefined): void {
    const node: HTMLElement | undefined = this.counts.get(value);
    if (node) {
      node.textContent = count === undefined ? "" : String(count);
    }
  }

  allow(value: T, allowed: boolean): void {
    const button: HTMLButtonElement | undefined = this.buttons.get(value);
    if (button) {
      button.disabled = !allowed;
    }
  }

  private step(event: KeyboardEvent): void {
    const step: number =
      event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    const open: T[] = this.values.filter(
      (value: T) => this.buttons.get(value)?.disabled === false,
    );
    if (step === 0 || open.length === 0) {
      return;
    }
    event.preventDefault();
    const next: T =
      open[(open.indexOf(this.value) + step + open.length) % open.length];
    this.onPick(next);
    this.buttons.get(next)?.focus();
  }
}

export class Finder {
  onSelect: (id: string) => void = () => undefined;
  onNeed: (set: PuzzleSet) => void = () => undefined;

  private readonly root: HTMLElement;
  private readonly input: HTMLInputElement;
  private readonly current: HTMLElement;
  private readonly panel: HTMLElement;
  private readonly list: HTMLElement;
  private readonly empty: HTMLElement;
  private readonly emptyText: HTMLElement;
  private readonly other: HTMLButtonElement;
  private readonly elsewhere: HTMLButtonElement;
  private readonly matches: HTMLElement;
  private readonly facts: HTMLElement;
  private readonly sets: Choice<PuzzleSet>;
  private readonly kinds: Choice<Kind>;
  private readonly lists = new Map<PuzzleSet, PuzzleSummary[]>();
  private readonly signatures = new Map<PuzzleSet, string>();
  private readonly cards = new Map<string, HTMLElement>();
  private folder: PuzzleSet = sets[0];
  private kind: Kind = kinds[0];
  private query = "";
  private shown: PuzzleSummary[] = [];
  private built: PuzzleSet | undefined;
  private opened = false;
  private roving = false;
  private active: string | undefined;
  private pointed: string | undefined;
  private spot = "";
  private selected: string | undefined;
  private running: string | undefined;

  constructor(root: HTMLElement) {
    this.root = root;
    this.input = element("input", "finder-input");
    this.input.type = "text";
    this.input.autocomplete = "off";
    this.input.spellcheck = false;
    this.input.placeholder = searchHint;
    this.input.title = "Search the puzzles ( / )";
    this.input.setAttribute("role", "combobox");
    this.input.setAttribute("aria-label", "Search the puzzles by ID");
    this.input.setAttribute("aria-autocomplete", "list");
    this.input.setAttribute("aria-haspopup", "listbox");
    this.input.setAttribute("aria-expanded", "false");
    this.input.setAttribute("aria-controls", listId);
    this.sets = new Choice<PuzzleSet>(
      "finder-sets",
      "Folder of the puzzles",
      sets,
      setNames,
    );
    this.kinds = new Choice<Kind>(
      "finder-kinds",
      "Puzzles to list",
      kinds,
      kindNames,
    );
    this.current = element("span", "finder-current-id");
    const chosen: HTMLElement = element("span", "finder-current");
    chosen.append(
      this.current,
      element("span", "finder-current-hint", currentHint),
    );
    const field: HTMLElement = element("div", "finder-field");
    field.append(this.input, chosen);
    const box: HTMLElement = element("div", "finder-box");
    box.append(icon("search"), field, this.sets.group);

    this.matches = element("span", "finder-matches");
    this.elsewhere = element("button", "choice finder-elsewhere");
    this.elsewhere.type = "button";
    const tally: HTMLElement = element("div", "finder-tally");
    tally.append(this.matches, this.elsewhere);
    const head: HTMLElement = element("div", "finder-head");
    head.append(this.kinds.group, tally);
    this.list = element("div", "finder-list");
    this.list.id = listId;
    this.list.setAttribute("role", "listbox");
    this.list.setAttribute("aria-label", "Puzzles");
    this.emptyText = element("p", "finder-empty-text");
    this.other = element("button", "button finder-other");
    this.other.type = "button";
    this.empty = element("div", "finder-empty");
    this.empty.append(this.emptyText, this.other);
    this.facts = element("span", "finder-facts");
    const foot: HTMLElement = element("div", "finder-foot");
    foot.append(this.facts, element("span", "finder-keys", keysHint));
    this.panel = element("div", "finder-panel");
    this.panel.hidden = true;
    this.panel.append(head, this.list, this.empty, foot);
    root.append(box, this.panel);
    this.wire(box);
    this.label();
  }

  private wire(box: HTMLElement): void {
    const { root } = this;
    this.sets.onPick = (set: PuzzleSet): void => {
      this.browse(set);
      this.input.focus();
    };
    this.kinds.onPick = (kind: Kind): void => {
      this.kind = kind;
      this.kinds.show(kind);
      this.refine();
      this.list.scrollTop = 0;
    };
    this.other.addEventListener("click", () => {
      this.jump();
    });
    this.elsewhere.addEventListener("click", () => {
      this.jump();
    });
    box.addEventListener("mousedown", (event: MouseEvent) => {
      if (event.target !== this.input) {
        event.preventDefault();
        this.input.focus();
      }
    });
    this.panel.addEventListener("mousedown", (event: MouseEvent) => {
      event.preventDefault();
    });
    root.addEventListener("focusin", () => {
      this.open();
    });
    root.addEventListener("focusout", (event: FocusEvent) => {
      const next: EventTarget | null = event.relatedTarget;
      if (
        document.hasFocus() &&
        !(next instanceof Node && root.contains(next))
      ) {
        this.close();
      }
    });
    root.addEventListener("keydown", (event: KeyboardEvent) => {
      if (event.key === "Escape" && this.opened) {
        event.preventDefault();
        event.stopPropagation();
        this.close();
      }
    });
    this.input.addEventListener("keydown", (event: KeyboardEvent) => {
      this.key(event);
    });
    this.input.addEventListener("input", () => {
      this.query = this.input.value.trim().toLowerCase();
      this.roving = false;
      this.pointed = undefined;
      this.open();
      this.refine();
      this.list.scrollTop = 0;
    });
    this.list.addEventListener("click", (event: MouseEvent) => {
      const id: string | undefined = this.idOf(event.target);
      if (id !== undefined) {
        this.close();
        this.onSelect(id);
      }
    });
    this.list.addEventListener("pointermove", (event: PointerEvent) => {
      const spot = `${event.clientX},${event.clientY}`;
      if (spot !== this.spot) {
        this.spot = spot;
        this.pointed = this.idOf(event.target);
        this.describe();
      }
    });
    this.list.addEventListener("pointerleave", () => {
      this.pointed = undefined;
      this.describe();
    });
  }

  set(set: PuzzleSet, puzzles: PuzzleSummary[]): void {
    const signature: string = puzzles
      .map(
        ({ id, train, test, solved, cover }) =>
          `${id}:${train}:${test}:${solved}:${cover.join(";")}`,
      )
      .join("|");
    if (this.signatures.get(set) === signature) {
      return;
    }
    const first = !this.lists.has(set);
    this.signatures.set(set, signature);
    this.lists.set(set, puzzles);
    this.label();
    if (this.built === set) {
      this.built = undefined;
    }
    if (!this.opened) {
      return;
    }
    const top: number = this.list.scrollTop;
    this.build();
    this.refine();
    if (set === this.folder && first) {
      this.reveal();
    } else {
      this.list.scrollTop = top;
    }
  }

  browse(set: PuzzleSet): void {
    if (set === this.folder) {
      return;
    }
    this.folder = set;
    this.sets.show(set);
    if (this.kind === "solved" && this.solvedIn(set) === 0) {
      this.kind = kinds[0];
      this.kinds.show(this.kind);
    }
    this.label();
    if (!this.lists.has(set)) {
      this.onNeed(set);
    }
    if (this.opened) {
      this.build();
      this.refine();
      this.reveal();
    }
  }

  select(id: string | undefined): void {
    this.selected = id;
    this.current.textContent = id ?? "";
    this.root.classList.toggle("chosen", id !== undefined);
    this.decorate();
  }

  mark(running: string | undefined): void {
    this.running = running;
    this.decorate();
  }

  focus(): void {
    this.input.focus();
  }

  private open(): void {
    if (this.opened) {
      return;
    }
    this.opened = true;
    this.panel.hidden = false;
    this.root.classList.add("open");
    this.input.setAttribute("aria-expanded", "true");
    if (!this.lists.has(this.folder)) {
      this.onNeed(this.folder);
    }
    this.build();
    this.refine();
    this.reveal();
  }

  private close(): void {
    if (!this.opened) {
      return;
    }
    this.opened = false;
    this.panel.hidden = true;
    this.root.classList.remove("open");
    this.input.setAttribute("aria-expanded", "false");
    this.input.removeAttribute("aria-activedescendant");
    this.input.value = "";
    this.query = "";
    this.roving = false;
    this.pointed = undefined;
    const focused: Element | null = document.activeElement;
    if (focused instanceof HTMLElement && this.root.contains(focused)) {
      focused.blur();
    }
  }

  private build(): void {
    if (this.built === this.folder) {
      return;
    }
    const puzzles: PuzzleSummary[] | undefined = this.lists.get(this.folder);
    this.built = puzzles === undefined ? undefined : this.folder;
    this.cards.clear();
    this.list.replaceChildren(
      ...(puzzles ?? []).map((puzzle: PuzzleSummary) => {
        const card: HTMLElement = element("div", "finder-card");
        const thumb: HTMLElement = element("span", "finder-thumb");
        thumb.append(drawGrid(puzzle.cover, false));
        card.id = `finder-${puzzle.id}`;
        card.dataset.id = puzzle.id;
        card.classList.toggle("solved", puzzle.solved);
        card.setAttribute("role", "option");
        card.setAttribute(
          "aria-label",
          puzzle.solved ? `Puzzle ${puzzle.id}, solved` : `Puzzle ${puzzle.id}`,
        );
        card.append(thumb, element("span", "finder-id", puzzle.id));
        this.cards.set(puzzle.id, card);
        return card;
      }),
    );
    this.decorate();
  }

  private refine(): void {
    const puzzles: PuzzleSummary[] | undefined = this.lists.get(this.folder);
    const listed: PuzzleSummary[] = (puzzles ?? []).filter(
      ({ solved }) => this.kind === "all" || solved,
    );
    const matched: PuzzleSummary[] = listed.filter(({ id }) =>
      id.includes(this.query),
    );
    this.shown = [
      ...matched.filter(({ id }) => id.startsWith(this.query)),
      ...matched.filter(({ id }) => !id.startsWith(this.query)),
    ];
    const places = new Map<string, number>(
      this.shown.map(({ id }, index: number) => [id, index]),
    );
    for (const [id, card] of this.cards) {
      const place: number | undefined = places.get(id);
      card.hidden = place === undefined;
      card.style.order = String(place ?? 0);
    }
    this.matches.textContent =
      this.query === "" ? "" : `${this.shown.length} of ${listed.length}`;
    this.list.hidden = this.shown.length === 0;
    this.empty.hidden = this.shown.length > 0;
    this.emptyText.textContent = this.reason(puzzles);
    this.refer();
    this.activate(
      this.roving && this.active !== undefined && places.has(this.active)
        ? this.active
        : this.home(),
    );
  }

  private reason(puzzles: PuzzleSummary[] | undefined): string {
    const kind: string = this.kind === "solved" ? "solved " : "";
    if (puzzles === undefined) {
      return "Loading the puzzles";
    }
    if (this.query !== "") {
      return `No ${kind}${this.folder} puzzle has “${this.query}” in its ID.`;
    }
    return this.kind === "solved"
      ? `No ${this.folder} puzzle has a dataset yet.`
      : `The ${this.folder} folder has no puzzles.`;
  }

  private refer(): void {
    const other: PuzzleSet = this.others();
    const puzzles: PuzzleSummary[] | undefined = this.lists.get(other);
    const found: number =
      this.query === ""
        ? 0
        : (puzzles ?? []).filter(({ id }) => id.includes(this.query)).length;
    const text = `${found} in ${setNames[other]}`;
    if (this.query !== "" && puzzles === undefined) {
      this.onNeed(other);
    }
    this.other.textContent = text;
    this.other.hidden = found === 0;
    this.elsewhere.textContent = text;
    this.elsewhere.hidden = found === 0 || this.shown.length === 0;
  }

  private jump(): void {
    this.kind = kinds[0];
    this.kinds.show(this.kind);
    this.browse(this.others());
    this.input.focus();
  }

  private label(): void {
    const puzzles: PuzzleSummary[] | undefined = this.lists.get(this.folder);
    this.kinds.count("all", puzzles?.length);
    this.kinds.count(
      "solved",
      puzzles === undefined ? undefined : this.solvedIn(this.folder),
    );
    this.kinds.allow(
      "solved",
      this.kind === "solved" || this.solvedIn(this.folder) > 0,
    );
  }

  private decorate(): void {
    for (const [id, card] of this.cards) {
      card.setAttribute("aria-selected", String(id === this.selected));
      card.classList.toggle("running", id === this.running);
    }
  }

  private describe(): void {
    const id: string | undefined = this.pointed ?? this.active;
    const puzzle: PuzzleSummary | undefined = this.shown.find(
      (shown: PuzzleSummary) => shown.id === id,
    );
    this.facts.textContent = puzzle
      ? [
          puzzle.id,
          `${puzzle.train} train`,
          `${puzzle.test} test`,
          `first input ${sizeText(puzzle.cover)}`,
          ...(puzzle.solved ? ["solved"] : []),
        ].join(" · ")
      : "";
  }

  private activate(id: string | undefined): void {
    if (this.active !== undefined) {
      this.cards.get(this.active)?.classList.remove("active");
    }
    this.active = id;
    const card: HTMLElement | undefined =
      id === undefined ? undefined : this.cards.get(id);
    card?.classList.add("active");
    if (card && this.opened) {
      this.input.setAttribute("aria-activedescendant", card.id);
    } else {
      this.input.removeAttribute("aria-activedescendant");
    }
    this.describe();
  }

  private key(event: KeyboardEvent): void {
    const step: number | undefined = this.stepOf(event.key);
    if (event.key === "Enter" && this.opened && this.active !== undefined) {
      const id: string = this.active;
      event.preventDefault();
      this.close();
      this.onSelect(id);
    } else if (event.key === "Enter" && this.opened && !this.other.hidden) {
      event.preventDefault();
      this.jump();
    } else if (step !== undefined) {
      event.preventDefault();
      this.open();
      this.move(step);
    }
  }

  private stepOf(key: string): number | undefined {
    const roving: boolean = this.roving || this.query === "";
    switch (key) {
      case "ArrowDown":
        return this.columns();
      case "ArrowUp":
        return -this.columns();
      case "PageDown":
        return this.columns() * pageRows;
      case "PageUp":
        return -this.columns() * pageRows;
      case "ArrowRight":
        return roving ? 1 : undefined;
      case "ArrowLeft":
        return roving ? -1 : undefined;
      case "Home":
        return roving ? -Infinity : undefined;
      case "End":
        return roving ? Infinity : undefined;
      default:
        return undefined;
    }
  }

  private move(step: number): void {
    if (this.shown.length === 0) {
      return;
    }
    const current: number = this.shown.findIndex(
      ({ id }) => id === this.active,
    );
    const next: number =
      current < 0
        ? 0
        : Math.max(0, Math.min(this.shown.length - 1, current + step));
    const { id } = this.shown[next];
    this.roving = true;
    this.pointed = undefined;
    this.activate(id);
    this.see(id, false);
  }

  private columns(): number {
    const top = (puzzle: PuzzleSummary | undefined): number | undefined =>
      puzzle === undefined ? undefined : this.cards.get(puzzle.id)?.offsetTop;
    const first: number | undefined = top(this.shown.at(0));
    const across: number = this.shown.findIndex(
      (puzzle: PuzzleSummary) => top(puzzle) !== first,
    );
    return Math.max(1, across < 0 ? this.shown.length : across);
  }

  private see(id: string, centered: boolean): void {
    const card: HTMLElement | undefined = this.cards.get(id);
    if (!card) {
      return;
    }
    const { scrollTop, clientHeight } = this.list;
    const top: number = card.offsetTop;
    const bottom: number = top + card.offsetHeight;
    if (centered) {
      this.list.scrollTop = top - (clientHeight - card.offsetHeight) / 2;
    } else if (top < scrollTop + margin) {
      this.list.scrollTop = top - margin;
    } else if (bottom > scrollTop + clientHeight - margin) {
      this.list.scrollTop = bottom - clientHeight + margin;
    }
  }

  private reveal(): void {
    if (this.active === undefined) {
      this.list.scrollTop = 0;
    } else {
      this.see(this.active, true);
    }
  }

  private home(): string | undefined {
    return this.query === "" &&
      this.shown.some(({ id }) => id === this.selected)
      ? this.selected
      : this.shown[0]?.id;
  }

  private others(): PuzzleSet {
    return this.folder === "training" ? "evaluation" : "training";
  }

  private solvedIn(set: PuzzleSet): number {
    return (this.lists.get(set) ?? []).filter(({ solved }) => solved).length;
  }

  private idOf(target: EventTarget | null): string | undefined {
    return target instanceof Element
      ? target.closest<HTMLElement>(".finder-card")?.dataset.id
      : undefined;
  }
}
