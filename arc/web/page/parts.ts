import type { Grid } from "../src/model.ts";
import { highlight } from "./code.ts";
import { drawGrid, sizeOf, type Size } from "./grids.ts";
import { solid } from "./orbit.ts";

export interface Change {
  name: string;
  before: string | undefined;
  after: string | undefined;
}

export interface Arrangement {
  columns: number;
  cells: number[];
}

export interface Frame {
  gap: number;
  cardWidth: number;
  cardHeight: number;
  largest: number;
}

const ruledFrom = 6;
const identity = "id";

export function element<K extends keyof HTMLElementTagNameMap>(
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

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function shown(value: unknown): string {
  return typeof value === "string" ? value : (JSON.stringify(value) ?? "");
}

export function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

export function crisp(cell: number): number {
  return cell >= 3 ? Math.floor(cell) : Math.max(0.5, Math.floor(cell * 2) / 2);
}

export function sized(grid: Grid, cell: number): HTMLElement {
  const { rows, columns }: Size = sizeOf(grid);
  const width: number = Math.max(1, columns) * cell;
  const height: number = Math.max(1, rows) * cell;
  const svg: SVGSVGElement = drawGrid(grid, cell >= ruledFrom);
  svg.setAttribute("width", String(width));
  svg.setAttribute("height", String(height));
  return solid(grid, svg, width, height);
}

export function arrange(
  cards: readonly (readonly Grid[])[],
  width: number,
  height: number,
  { gap, cardWidth, cardHeight, largest }: Frame,
): Arrangement {
  let best: Arrangement = { columns: 1, cells: cards.map(() => 1) };
  let bestScore = -Infinity;
  for (let columns = 1; columns <= cards.length; columns += 1) {
    const rows: number = Math.ceil(cards.length / columns);
    const bodyWidth: number =
      (width - gap * (columns - 1)) / columns - cardWidth;
    const bodyHeight: number = (height - gap * (rows - 1)) / rows - cardHeight;
    const cells: number[] = cards.map((grids: readonly Grid[]) => {
      const sizes: Size[] = grids.map(sizeOf);
      return Math.min(
        largest,
        bodyWidth /
          Math.max(
            1,
            sizes.reduce((sum: number, size: Size) => sum + size.columns, 0),
          ),
        bodyHeight / Math.max(1, ...sizes.map((size: Size) => size.rows)),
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

export function codeBlock(source: string): HTMLElement {
  const code: HTMLElement = element("div", "code");
  for (const line of source.split("\n")) {
    const row: HTMLElement = element("div", "code-line");
    row.style.setProperty(
      "--indent",
      String(line.length - line.trimStart().length),
    );
    row.append(highlight(line));
    code.append(row);
  }
  return code;
}

export function changes(before: unknown, after: unknown): Change[] {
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

export function property({ name, before, after }: Change): HTMLElement {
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
