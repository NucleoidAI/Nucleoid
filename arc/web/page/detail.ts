import type {
  Display,
  Execution,
  Finding,
  Grid,
  Outcome,
  Scope,
  Search,
  State,
  Step,
  Synthesis,
  Trace,
  TraceObject,
} from "../src/model.ts";
import { highlight } from "./code.ts";
import { sizeOf, sizeText, type Size } from "./grids.ts";
import { icon } from "./icons.ts";
import { compact, money } from "./motion.ts";
import {
  arrange,
  changes,
  codeBlock,
  crisp,
  element,
  plural,
  property,
  shown,
  sized,
  type Arrangement,
  type Frame,
} from "./parts.ts";
import {
  placeOf,
  routineText,
  shareText,
  spaced,
  synthesizedTitle,
  type Source,
} from "./story.ts";

export interface Box {
  width: number;
  height: number;
}

export interface Hooks {
  open: (id: string) => void;
}

interface Shot {
  label: string;
  grid: Grid;
}

const pairFrame: Frame = {
  gap: 10,
  cardWidth: 50,
  cardHeight: 46,
  largest: 26,
};
const largestCell = 36;
const shotGap = 14;
const arrowWidth = 14;
const captionHeight = 24;
const shotsShare = 0.5;
const shotsLimit = 300;
const shotsLeast = 90;
const verdictHeight = 96;
const maskBox = 84;
const largestMaskCell = 12;
const tileBox = 64;
const staggerLimit = 14;
const findingLimit = 12;
const valueLimit = 80;
const identity = "id";
const puzzleId = /^[0-9a-f]{8}$/;

function note(text: string): HTMLElement {
  return element("p", "trace-note", text);
}

function alertText(text: string): HTMLElement {
  return element("pre", "trace-alert", text);
}

function heading(text: string): HTMLElement {
  return element("h4", "trace-heading", text);
}

function clipped(value: unknown): string {
  const text: string = shown(value);
  return text.length > valueLimit ? `${text.slice(0, valueLimit)}…` : text;
}

function staggered<T extends HTMLElement>(node: T, index: number): T {
  node.style.setProperty("--i", String(Math.min(index, staggerLimit)));
  return node;
}

function shots(
  list: readonly Shot[],
  width: number,
  height: number,
  arrows: boolean,
): HTMLElement {
  const row: HTMLElement = element("div", "shots");
  const sizes: Size[] = list.map(({ grid }) => sizeOf(grid));
  const between: number = Math.max(0, list.length - 1);
  const spent: number =
    between * shotGap + (arrows ? between * (arrowWidth + shotGap) : 0);
  const cell: number = crisp(
    Math.min(
      largestCell,
      (width - spent) /
        Math.max(
          1,
          sizes.reduce((sum: number, size: Size) => sum + size.columns, 0),
        ),
      (height - captionHeight) /
        Math.max(1, ...sizes.map((size: Size) => size.rows)),
    ),
  );
  for (const [index, { label, grid }] of list.entries()) {
    if (index > 0 && arrows) {
      row.append(element("span", "arrow", "→"));
    }
    const figure: HTMLElement = staggered(element("figure", "shot"), index);
    figure.append(
      sized(grid, cell),
      element("figcaption", "shot-label", `${label} · ${sizeText(grid)}`),
    );
    row.append(figure);
  }
  return row;
}

function shotsHeight(box: Box): number {
  return Math.max(shotsLeast, Math.min(shotsLimit, box.height * shotsShare));
}

function tile(grid: Grid, label: string, index: number): HTMLElement {
  const { rows, columns }: Size = sizeOf(grid);
  const figure: HTMLElement = staggered(element("figure", "shot small"), index);
  figure.append(
    sized(
      grid,
      crisp(Math.min(largestMaskCell, tileBox / Math.max(1, rows, columns))),
    ),
    element("figcaption", "shot-label", label),
  );
  return figure;
}

function board(trace: Trace, { width, height }: Box): HTMLElement {
  const cards: { title: string; grids: Grid[] }[] = [
    ...trace.train.map(({ input, output }, index: number) => ({
      title: `Train ${index + 1}`,
      grids: [input, output],
    })),
    ...(trace.test_input
      ? [{ title: "Test input", grids: [trace.test_input] }]
      : []),
  ];
  const { columns, cells }: Arrangement = arrange(
    cards.map(({ grids }) => grids),
    width,
    height,
    pairFrame,
  );
  const root: HTMLElement = element("div", "trace-pairs");
  root.style.setProperty("--pair-columns", String(columns));
  root.style.setProperty(
    "--pair-rows",
    String(Math.ceil(cards.length / columns)),
  );
  for (const [index, { title, grids }] of cards.entries()) {
    const card: HTMLElement = staggered(element("div", "trace-pair"), index);
    const body: HTMLElement = element("div", "pair-body");
    for (const [at, grid] of grids.entries()) {
      if (at > 0) {
        body.append(element("span", "arrow", "→"));
      }
      body.append(sized(grid, cells[index]));
    }
    card.append(element("span", "pair-title", title), body);
    root.append(card);
  }
  return root;
}

function findingsList(findings: readonly Finding[]): HTMLElement[] {
  if (findings.length === 0) {
    return [];
  }
  const list: HTMLElement = element("ul", "findings");
  for (const { code, path, expected, actual } of findings.slice(
    0,
    findingLimit,
  )) {
    const item: HTMLElement = element("li", "finding");
    item.append(element("span", "finding-code", spaced(code)));
    if (path.length > 0) {
      item.append(element("span", "finding-path", path.join(" › ")));
    }
    if (expected !== undefined) {
      item.append(
        element("span", "finding-want", `expected ${clipped(expected)}`),
      );
    }
    if (actual !== undefined) {
      item.append(element("span", "finding-got", `actual ${clipped(actual)}`));
    }
    list.append(item);
  }
  if (findings.length > findingLimit) {
    list.append(
      element(
        "li",
        "finding more",
        `and ${findings.length - findingLimit} more`,
      ),
    );
  }
  return [list];
}

function objectCard(object: TraceObject, index: number): HTMLElement {
  const card: HTMLElement = staggered(element("article", "object"), index);
  const grids: Grid[] = [object.input, object.output].filter(
    (grid: Grid | null) => grid !== null,
  );
  const span: number = Math.max(
    1,
    ...grids.flatMap((grid: Grid) => {
      const { rows, columns }: Size = sizeOf(grid);
      return [rows, columns];
    }),
  );
  const cell: number = crisp(Math.min(largestMaskCell, maskBox / span));
  const masks: HTMLElement = element("div", "object-masks");
  for (const [at, grid] of grids.entries()) {
    if (at > 0) {
      masks.append(element("span", "arrow", "→"));
    }
    masks.append(sized(grid, cell));
  }
  const text: HTMLElement = element("div", "object-text");
  text.append(element("h4", "object-name", object.name));
  if (object.implementation !== null) {
    const code: HTMLElement = element("code", "object-code");
    code.append(highlight(object.implementation));
    text.append(code);
  }
  const before: State | null = object.input_value ?? object.output_value;
  const after: State | null = object.output_value ?? object.input_value;
  const properties: HTMLElement = element("ul", "properties");
  properties.append(...changes(before, after).map(property));
  text.append(properties);
  card.append(masks, text);
  return card;
}

function objectList(objects: readonly TraceObject[]): HTMLElement[] {
  if (objects.length === 0) {
    return [];
  }
  const list: HTMLElement = element("div", "objects");
  list.append(...objects.map(objectCard));
  return [list];
}

function stateTable(objects: readonly State[]): HTMLElement[] {
  if (objects.length === 0) {
    return [];
  }
  const names: string[] = [
    ...new Set(objects.flatMap((object: State) => Object.keys(object))),
  ];
  const columns: string[] = [
    ...names.filter((name: string) => name === identity),
    ...names.filter((name: string) => name !== identity),
  ];
  const table: HTMLTableElement = element("table", "states");
  const head: HTMLTableRowElement = table.createTHead().insertRow();
  for (const name of columns) {
    head.append(element("th", "", name));
  }
  const body: HTMLTableSectionElement = table.createTBody();
  for (const object of objects) {
    const row: HTMLTableRowElement = body.insertRow();
    for (const name of columns) {
      row.append(
        element("td", "", name in object ? clipped(object[name]) : ""),
      );
    }
  }
  const wrap: HTMLElement = element("div", "states-wrap");
  wrap.append(table);
  return [wrap];
}

function propertiesOf(value: State): HTMLElement {
  const list: HTMLElement = element("ul", "properties");
  list.append(...changes(value, value).map(property));
  return list;
}

function tallies(synthesis: Synthesis): HTMLElement[] {
  const row: HTMLElement = element("p", "tallies");
  const entries: [string, string[], string][] = [
    ["validated", synthesis.validated, "good"],
    ["rejected", synthesis.rejected, "bad"],
    ["not drawn yet", synthesis.undrawn, "quiet"],
  ];
  for (const [label, names, tone] of entries) {
    if (names.length > 0) {
      const chip: HTMLElement = element(
        "span",
        "tally",
        `${names.length} ${label}`,
      );
      chip.dataset.tone = tone;
      chip.title = names.join(", ");
      row.append(chip);
    }
  }
  return row.childElementCount > 0 ? [row] : [];
}

function keptPair(synthesis: Synthesis, box: Box): HTMLElement[] {
  return synthesis.kept
    ? [
        heading("Synthesized pair kept"),
        shots(
          [
            { label: "Input", grid: synthesis.kept.input },
            { label: "Output", grid: synthesis.kept.output },
          ],
          box.width,
          shotsHeight(box),
          true,
        ),
      ]
    : [];
}

function executions(list: readonly Execution[]): HTMLElement[] {
  return list.flatMap(
    ({ scope, pair, objects, findings, tries_left }): HTMLElement[] => {
      const place: string = placeOf(scope, pair);
      return [
        heading(`${place} · Output states`),
        ...stateTable(objects),
        ...findingsList(findings),
        ...(tries_left === null
          ? []
          : [
              alertText(
                tries_left === 0
                  ? `${place} failed · no other instances left · needs a different declaration`
                  : `${place} failed · ${plural(tries_left, "different set", "different sets")} of instances left`,
              ),
            ]),
      ];
    },
  );
}

function opener(id: string, hooks: Hooks): HTMLElement {
  if (!puzzleId.test(id)) {
    const label: HTMLElement = element("span", "opener plain", id);
    label.title = "A shared example dataset, which belongs to no puzzle";
    return label;
  }
  const button: HTMLButtonElement = element("button", "opener", id);
  button.type = "button";
  button.title = `Show puzzle ${id}`;
  button.addEventListener("click", () => {
    hooks.open(id);
  });
  return button;
}

function placeShots(
  scope: Scope | null,
  pair: number | null,
  trace: Trace | undefined,
  box: Box,
): HTMLElement[] {
  if (scope === "train" && pair !== null) {
    const found = trace?.train[pair - 1];
    return found
      ? [
          shots(
            [
              { label: `Train ${pair} input`, grid: found.input },
              { label: `Train ${pair} output`, grid: found.output },
            ],
            box.width,
            shotsHeight(box),
            true,
          ),
        ]
      : [];
  }
  return scope === "test" && trace?.test_input
    ? [
        shots(
          [{ label: "Test input", grid: trace.test_input }],
          box.width,
          shotsHeight(box),
          false,
        ),
      ]
    : [];
}

function displayBody(
  display: Display,
  trace: Trace | undefined,
  box: Box,
  hooks: Hooks,
): HTMLElement[] {
  switch (display.kind) {
    case "puzzle_read":
      return trace && trace.train.length > 0
        ? [board(trace, box)]
        : [note("The agent read the training pairs and the test input.")];
    case "examples_listed":
      return [
        note(
          `The workbench offers ${plural(display.count, "solved puzzle", "solved puzzles")} as examples.`,
        ),
      ];
    case "example_read": {
      const line: HTMLElement = note(
        display.view === "world_model"
          ? "The agent read the world model of example "
          : "The agent read example ",
      );
      line.append(opener(display.id, hooks));
      return [line];
    }
    case "grammar_read":
      return [note("The agent read the grammar of the dataset code.")];
    case "status_read":
      return [
        note("The agent asked the workbench what is done and what remains."),
      ];
    case "components_separated": {
      const tiles: HTMLElement = element("div", "tiles");
      tiles.append(
        ...display.components.map((grid: Grid, index: number) =>
          tile(grid, `#${index + 1}`, index),
        ),
      );
      return [
        shots(
          [{ label: "Grid", grid: display.matrix }],
          box.width,
          shotsHeight(box),
          false,
        ),
        heading(plural(display.components.length, "component", "components")),
        tiles,
      ];
    }
    case "model_defined": {
      const facts: HTMLElement = element("p", "model-facts");
      facts.append(
        element("span", "fact-name", "Revision"),
        element("span", "fact-value", String(display.revision)),
        element("span", "fact-name", "Output canvas"),
        element("span", "fact-value", display.output_canvas),
      );
      return [
        facts,
        codeBlock(
          [display.class_declaration, ...display.declarations].join("\n\n"),
        ),
      ];
    }
    case "training_instances_set":
      return [
        shots(
          [
            { label: "Input", grid: display.input },
            { label: "Output", grid: display.output },
          ],
          box.width,
          shotsHeight(box),
          true,
        ),
        ...findingsList(display.findings),
        ...objectList(display.objects),
      ];
    case "test_instances_set":
      return [
        shots(
          [{ label: "Test input", grid: display.input }],
          box.width,
          shotsHeight(box),
          false,
        ),
        ...findingsList(display.findings),
        ...objectList(display.objects),
      ];
    case "executed":
      return [
        ...executions(display.executions),
        ...(display.kept
          ? [
              note(
                display.kept.from === display.kept.revision
                  ? `World model ${display.kept.revision} is kept.`
                  : `World model ${display.kept.from} is kept, now as revision ${display.kept.revision}.`,
              ),
            ]
          : []),
      ];
    case "copies_synthesized":
      return [
        shots(
          [
            { label: `Train ${display.pair} input`, grid: display.source },
            { label: "Synthesized input", grid: display.input },
          ],
          box.width,
          shotsHeight(box),
          true,
        ),
        note(
          `Every object is ${routineText(display.routine)}: ${plural(display.copies, "copy", "copies")}.`,
        ),
      ];
    case "copies_executed":
      return [
        heading(synthesizedTitle(display.pair, display.variation)),
        ...tallies(display.synthesis),
        ...findingsList(display.findings),
        ...objectList(display.objects),
      ];
    case "copy_rendered":
      return [
        shots(
          [
            { label: "Input", grid: display.input },
            { label: "Output", grid: display.output },
          ],
          box.width,
          shotsHeight(box),
          true,
        ),
        propertiesOf(display.output_value),
        ...tallies(display.synthesis),
        ...findingsList(display.findings),
        ...keptPair(display.synthesis, box),
      ];
    case "output_rendered":
      return [
        shots(
          [
            { label: "Input", grid: display.input },
            { label: "Output", grid: display.output },
          ],
          box.width,
          shotsHeight(box),
          true,
        ),
        propertiesOf(display.output_value),
        ...findingsList(display.findings),
      ];
    case "submitted":
      return [
        ...(display.overridden
          ? [alertText("Submitted although checks were open.")]
          : []),
        ...findingsList(display.findings),
        ...objectList(display.objects),
      ];
    case "other":
      return [note(`The workbench carried out ${spaced(display.name)}.`)];
  }
}

function stepBody(
  step: Step,
  trace: Trace | undefined,
  box: Box,
  hooks: Hooks,
): HTMLElement[] {
  switch (step.kind) {
    case "turn":
      return [];
    case "remark":
    case "reasoning":
      return [element("blockquote", "trace-quote", step.text)];
    case "retrying":
    case "tool_failed":
    case "fault":
      return [alertText(step.error)];
    case "unfinished":
      return [
        note(
          step.stuck
            ? "The agent's calls brought nothing new, so the solver starts over with a fresh conversation."
            : "The agent stopped before it submitted a prediction, so the solver tells it to go on.",
        ),
      ];
    case "refused":
      return [
        ...placeShots(step.scope, step.pair, trace, box),
        ...(step.issues.length === 0
          ? [note("The workbench refused the call and changed nothing.")]
          : findingsList(step.issues)),
        ...(step.diagnostic === null ? [] : [alertText(step.diagnostic)]),
      ];
    case "call":
      return displayBody(step.display, trace, box, hooks);
  }
}

function searchBody(search: Search, hooks: Hooks): HTMLElement[] {
  const facts: string[] = [
    `${plural(search.examples, "dataset", "datasets")} searched with ${search.model}`,
    ...(search.requests === null
      ? []
      : [plural(search.requests, "request", "requests")]),
    ...(search.input === null ? [] : [`${compact(search.input)} input tokens`]),
    ...(search.cost === null ? [] : [money(search.cost)]),
  ];
  const head: HTMLElement = note(facts.join(" · "));
  if (search.error !== null) {
    return [head, alertText(search.error)];
  }
  if (search.related === null) {
    return [head, element("div", "scan")];
  }
  const list: HTMLElement = element("ol", "related");
  for (const [index, related] of search.related.entries()) {
    const item: HTMLElement = staggered(element("li", "related-item"), index);
    const bar: HTMLElement = element("span", "related-bar");
    const fill: HTMLElement = element("span", "related-fill");
    fill.style.setProperty("--share", String(related.relevance));
    bar.append(fill);
    const moves: string = Object.entries(related.changes)
      .map(([name, count]: [string, number]) => `${count} ${name}`)
      .join(", ");
    item.append(
      opener(related.id, hooks),
      bar,
      element("span", "related-share", shareText(related.relevance)),
      element(
        "span",
        "related-closest",
        related.closest === null ? "" : `closest ${shareText(related.closest)}`,
      ),
      element("span", "related-changes", moves),
    );
    list.append(item);
  }
  return search.related.length === 0
    ? [head, note("No related dataset was found.")]
    : [head, list];
}

function outcomeBody(
  outcome: Outcome | null,
  error: string | null,
  stopped: boolean,
  box: Box,
): HTMLElement[] {
  const verdict: HTMLElement = element("div", "verdict");
  if (!outcome) {
    verdict.dataset.tone = stopped ? "warn" : "bad";
    verdict.append(
      icon(stopped ? "stop" : "alert"),
      element("strong", "verdict-title", stopped ? "Stopped" : "Failed"),
      element(
        "span",
        "verdict-sub",
        stopped
          ? "The run was stopped before a prediction was submitted"
          : "The run ended without a prediction to compare",
      ),
    );
    return [verdict, ...(error === null ? [] : [alertText(error)])];
  }
  const exact: boolean = outcome.difference === 0;
  verdict.dataset.tone = exact ? "good" : "bad";
  verdict.append(
    icon(exact ? "check" : "cross"),
    element(
      "strong",
      "verdict-title",
      exact
        ? "Exact match"
        : plural(outcome.difference, "cell differs", "cells differ"),
    ),
    element(
      "span",
      "verdict-sub",
      "Both canvases cropped to their nonzero cells",
    ),
  );
  return [
    verdict,
    shots(
      [
        { label: "Expected", grid: outcome.expected },
        { label: "Predicted", grid: outcome.result },
      ],
      box.width,
      Math.max(shotsLeast, box.height - verdictHeight),
      false,
    ),
    ...(outcome.overridden
      ? [alertText("Submitted although checks were open.")]
      : []),
    ...findingsList(outcome.checks),
  ];
}

export function detailOf(
  source: Source,
  trace: Trace | undefined,
  box: Box,
  hooks: Hooks,
): HTMLElement[] {
  switch (source.type) {
    case "step":
      return stepBody(source.step, trace, box, hooks);
    case "search":
      return searchBody(source.search, hooks);
    case "outcome":
      return outcomeBody(source.outcome, source.error, source.stopped, box);
  }
}
