import type {
  Grid,
  PuzzleDetail,
  PuzzleObject,
  PuzzlePair,
  Role,
} from "../src/model.ts";
import { highlight } from "./code.ts";
import { drawGrid, sizeOf, sizeText, type Size } from "./grids.ts";

type Tab = "pairs" | "objects" | "model";

interface Arrangement {
  columns: number;
  cells: number[];
}

interface Change {
  name: string;
  before: string | undefined;
  after: string | undefined;
}

const roles: Readonly<Record<Role, string>> = {
  train: "Train",
  test: "Test",
  case: "Use case",
};

const gap = 10;
const cardWidth = 58;
const cardHeight = 58;
const largestCell = 30;
const ruledFrom = 6;
const maskBox = 92;
const largestMaskCell = 12;
const identity = "id";

function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node: HTMLElementTagNameMap[K] = document.createElement(tag);
  node.className = className;
  if (text !== undefined) {
    node.textContent = text;
  }
  return node;
}

export function titleOf({ role, number }: PuzzlePair): string {
  return `${roles[role]} ${number}`;
}

function crisp(cell: number): number {
  return cell >= 3 ? Math.floor(cell) : Math.max(0.5, Math.floor(cell * 2) / 2);
}

function sized(grid: Grid, cell: number): SVGSVGElement {
  const { rows, columns }: Size = sizeOf(grid);
  const svg: SVGSVGElement = drawGrid(grid, cell >= ruledFrom);
  svg.setAttribute("width", String(Math.max(1, columns) * cell));
  svg.setAttribute("height", String(Math.max(1, rows) * cell));
  return svg;
}

function arrange(
  pairs: readonly PuzzlePair[],
  width: number,
  height: number,
): Arrangement {
  let best: Arrangement = { columns: 1, cells: pairs.map(() => 1) };
  let bestScore = -Infinity;
  for (let columns = 1; columns <= pairs.length; columns += 1) {
    const rows: number = Math.ceil(pairs.length / columns);
    const bodyWidth: number =
      (width - gap * (columns - 1)) / columns - cardWidth;
    const bodyHeight: number = (height - gap * (rows - 1)) / rows - cardHeight;
    const cells: number[] = pairs.map(({ input, output }) => {
      const from: Size = sizeOf(input);
      const to: Size = sizeOf(output);
      return Math.min(
        largestCell,
        bodyWidth / Math.max(1, from.columns + to.columns),
        bodyHeight / Math.max(1, from.rows, to.rows),
      );
    });
    const score: number = cells.reduce(
      (sum: number, cell: number) => sum + Math.log(Math.max(cell, 0.01)),
      0,
    );
    if (score > bestScore) {
      bestScore = score;
      best = { columns, cells: cells.map(crisp) };
    }
  }
  return best;
}

function shown(value: unknown): string {
  return typeof value === "string" ? value : JSON.stringify(value);
}

function changes(before: unknown, after: unknown): Change[] {
  const from: Record<string, unknown> = isRecord(before) ? before : {};
  const to: Record<string, unknown> = isRecord(after) ? after : {};
  return [...new Set([...Object.keys(from), ...Object.keys(to)])]
    .filter((name: string) => name !== identity)
    .map((name: string) => ({
      name,
      before: name in from ? shown(from[name]) : undefined,
      after: name in to ? shown(to[name]) : undefined,
    }));
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function property({ name, before, after }: Change): HTMLElement {
  const item: HTMLElement = element("li", "property");
  item.append(element("span", "property-name", name));
  if (before !== undefined && after !== undefined && before !== after) {
    item.classList.add("changed");
    item.append(
      element("span", "property-before", before),
      element("span", "property-arrow", "→"),
      element("span", "property-after", after),
    );
  } else if (before === undefined) {
    item.classList.add("added");
    item.append(element("span", "property-after", after ?? ""));
  } else if (after === undefined) {
    item.classList.add("removed");
    item.append(element("span", "property-before", before));
  } else {
    item.append(element("span", "property-same", after));
  }
  return item;
}

function objectCard(object: PuzzleObject): HTMLElement {
  const card: HTMLElement = element("article", "object");
  const { rows, columns }: Size = sizeOf(object.input);
  const cell: number = crisp(
    Math.min(largestMaskCell, maskBox / Math.max(1, rows, columns)),
  );
  const masks: HTMLElement = element("div", "object-masks");
  masks.append(
    sized(object.input, cell),
    element("span", "arrow", "→"),
    sized(object.output, cell),
  );
  const text: HTMLElement = element("div", "object-text");
  const code: HTMLElement = element("code", "object-code");
  code.append(highlight(object.implementation));
  const properties: HTMLElement = element("ul", "properties");
  properties.append(
    ...changes(object.input_value, object.output_value).map(property),
  );
  text.append(element("h4", "object-name", object.name), code, properties);
  card.append(masks, text);
  return card;
}

export class PuzzleView {
  private readonly view: HTMLElement;
  private readonly buttons: HTMLButtonElement[];
  private detail: PuzzleDetail | undefined;
  private tab: Tab = "pairs";
  private pair = 0;

  constructor(view: HTMLElement, tabs: HTMLElement) {
    this.view = view;
    this.buttons = [...tabs.querySelectorAll<HTMLButtonElement>("[data-tab]")];
    for (const button of this.buttons) {
      button.addEventListener("click", () => {
        this.open(button.dataset.tab as Tab);
      });
    }
    new ResizeObserver(() => {
      if (this.tab === "pairs") {
        this.render();
      }
    }).observe(view);
  }

  show(detail: PuzzleDetail | undefined): void {
    if (detail?.id !== this.detail?.id) {
      this.pair = 0;
    }
    this.detail = detail;
    this.render();
  }

  private open(tab: Tab): void {
    this.tab = tab;
    this.render();
  }

  private render(): void {
    for (const button of this.buttons) {
      const selected: boolean = button.dataset.tab === this.tab;
      button.setAttribute("aria-selected", String(selected));
      button.tabIndex = selected ? 0 : -1;
    }
    this.view.dataset.tab = this.tab;
    if (!this.detail) {
      this.view.replaceChildren();
      return;
    }
    if (this.tab === "pairs") {
      this.view.replaceChildren(this.pairs(this.detail));
    } else if (this.tab === "objects") {
      this.view.replaceChildren(...this.objects(this.detail));
    } else {
      this.view.replaceChildren(this.model(this.detail));
    }
  }

  private pairs({ pairs }: PuzzleDetail): HTMLElement {
    const style: CSSStyleDeclaration = getComputedStyle(this.view);
    const width: number =
      this.view.clientWidth -
      parseFloat(style.paddingLeft) -
      parseFloat(style.paddingRight);
    const height: number =
      this.view.clientHeight -
      parseFloat(style.paddingTop) -
      parseFloat(style.paddingBottom);
    const { columns, cells }: Arrangement = arrange(pairs, width, height);
    const board: HTMLElement = element("div", "pairs");
    board.style.setProperty("--pair-columns", String(columns));
    board.style.setProperty(
      "--pair-rows",
      String(Math.ceil(pairs.length / columns)),
    );
    for (const [index, pair] of pairs.entries()) {
      const card: HTMLButtonElement = element("button", `pair ${pair.role}`);
      card.type = "button";
      card.title = `Show the objects of ${titleOf(pair)}`;
      const head: HTMLElement = element("span", "pair-head");
      head.append(
        element("span", "pair-title", titleOf(pair)),
        element(
          "span",
          "pair-facts",
          `${sizeText(pair.input)} → ${sizeText(pair.output)} · ${pair.objects.length} ${pair.objects.length === 1 ? "object" : "objects"}`,
        ),
      );
      const body: HTMLElement = element("span", "pair-body");
      body.append(
        sized(pair.input, cells[index]),
        element("span", "arrow", "→"),
        sized(pair.output, cells[index]),
      );
      card.append(head, body);
      card.addEventListener("click", () => {
        this.pair = index;
        this.open("objects");
      });
      board.append(card);
    }
    return board;
  }

  private objects({ pairs }: PuzzleDetail): HTMLElement[] {
    const current: number = Math.min(this.pair, pairs.length - 1);
    const strip: HTMLElement = element("div", "pair-strip");
    strip.setAttribute("role", "tablist");
    for (const [index, pair] of pairs.entries()) {
      const chip: HTMLButtonElement = element(
        "button",
        `chip ${pair.role}`,
        titleOf(pair),
      );
      chip.type = "button";
      chip.setAttribute("role", "tab");
      chip.setAttribute("aria-selected", String(index === current));
      chip.addEventListener("click", () => {
        this.pair = index;
        this.render();
      });
      strip.append(chip);
    }
    const list: HTMLElement = element("div", "objects");
    const { objects } = pairs[current];
    if (objects.length === 0) {
      list.append(element("p", "empty", "This pair has no objects."));
    }
    list.append(...objects.map(objectCard));
    return [strip, list];
  }

  private model(detail: PuzzleDetail): HTMLElement {
    const box: HTMLElement = element("div", "model");
    const facts: HTMLElement = element("p", "model-facts");
    facts.append(
      element("span", "fact-name", "Output canvas"),
      element("span", "fact-value", detail.output_canvas),
    );
    const code: HTMLElement = element("div", "code");
    const source: string = [
      detail.class_declaration,
      ...detail.declarations,
    ].join("\n\n");
    for (const line of source.split("\n")) {
      const row: HTMLElement = element("div", "code-line");
      row.style.setProperty(
        "--indent",
        String(line.length - line.trimStart().length),
      );
      row.append(highlight(line));
      code.append(row);
    }
    box.append(facts, code);
    return box;
  }
}
