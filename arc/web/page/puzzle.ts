import type {
  PuzzleDetail,
  PuzzleObject,
  PuzzlePair,
  Role,
  WorldModel,
} from "../src/model.ts";
import { highlight } from "./code.ts";
import { sizeOf, sizeText, type Size } from "./grids.ts";
import {
  arrange,
  changes,
  codeBlock,
  crisp,
  element,
  plural,
  property,
  sized,
  type Arrangement,
  type Frame,
} from "./parts.ts";

type Tab = "pairs" | "objects" | "model";

const roles: Readonly<Record<Role, string>> = {
  train: "Train",
  test: "Test",
  case: "Use case",
};

const frame: Frame = { gap: 10, cardWidth: 58, cardHeight: 58, largest: 30 };
const maskBox = 92;
const largestMaskCell = 12;
const unsolved = "This puzzle has no dataset yet";

export function titleOf({ role, number }: PuzzlePair): string {
  return `${roles[role]} ${number}`;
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
      if (this.view.dataset.tab === "pairs") {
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
    const model: WorldModel | null = this.detail?.model ?? null;
    const tab: Tab = model === null ? "pairs" : this.tab;
    for (const button of this.buttons) {
      const selected: boolean = button.dataset.tab === tab;
      const closed: boolean = model === null && button.dataset.tab !== "pairs";
      button.setAttribute("aria-selected", String(selected));
      button.tabIndex = selected ? 0 : -1;
      button.disabled = closed;
      button.title = closed && this.detail ? unsolved : "";
    }
    this.view.dataset.tab = tab;
    if (!this.detail) {
      this.view.replaceChildren();
      return;
    }
    if (model === null || tab === "pairs") {
      this.view.replaceChildren(this.pairs(this.detail));
    } else if (tab === "objects") {
      this.view.replaceChildren(...this.objects(this.detail));
    } else {
      this.view.replaceChildren(this.model(model));
    }
  }

  private pairs({ pairs, model }: PuzzleDetail): HTMLElement {
    const style: CSSStyleDeclaration = getComputedStyle(this.view);
    const width: number =
      this.view.clientWidth -
      parseFloat(style.paddingLeft) -
      parseFloat(style.paddingRight);
    const height: number =
      this.view.clientHeight -
      parseFloat(style.paddingTop) -
      parseFloat(style.paddingBottom);
    const { columns, cells }: Arrangement = arrange(
      pairs.map(({ input, output }) => [input, output]),
      width,
      height,
      frame,
    );
    const board: HTMLElement = element("div", "pairs");
    board.style.setProperty("--pair-columns", String(columns));
    board.style.setProperty(
      "--pair-rows",
      String(Math.ceil(pairs.length / columns)),
    );
    for (const [index, pair] of pairs.entries()) {
      const card: HTMLElement =
        model === null
          ? element("div", `pair plain ${pair.role}`)
          : this.opener(pair, index);
      card.title =
        model === null ? unsolved : `Show the objects of ${titleOf(pair)}`;
      const head: HTMLElement = element("span", "pair-head");
      head.append(
        element("span", "pair-title", titleOf(pair)),
        element(
          "span",
          "pair-facts",
          [
            `${sizeText(pair.input)} → ${sizeText(pair.output)}`,
            ...(model === null
              ? []
              : [plural(pair.objects.length, "object", "objects")]),
          ].join(" · "),
        ),
      );
      const body: HTMLElement = element("span", "pair-body");
      body.append(
        sized(pair.input, cells[index]),
        element("span", "arrow", "→"),
        sized(pair.output, cells[index]),
      );
      card.append(head, body);
      board.append(card);
    }
    return board;
  }

  private opener(pair: PuzzlePair, index: number): HTMLButtonElement {
    const card: HTMLButtonElement = element("button", `pair ${pair.role}`);
    card.type = "button";
    card.addEventListener("click", () => {
      this.pair = index;
      this.open("objects");
    });
    return card;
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

  private model(model: WorldModel): HTMLElement {
    const box: HTMLElement = element("div", "model");
    const facts: HTMLElement = element("p", "model-facts");
    facts.append(
      element("span", "fact-name", "Output canvas"),
      element("span", "fact-value", model.output_canvas),
    );
    box.append(
      facts,
      codeBlock([model.class_declaration, ...model.declarations].join("\n\n")),
    );
    return box;
  }
}
