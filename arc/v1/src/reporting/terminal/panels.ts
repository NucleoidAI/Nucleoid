import { stripVTControlCharacters, styleText } from "node:util";
import stringWidth from "string-width";
import type { ReadonlyGrid } from "../../domain/matrix.ts";
import { gridLines, gridWidth } from "./grid.ts";
import { colors, expand, frame, pad, width, wrap } from "./style.ts";
import { stateGridWidth, valueLines } from "./value.ts";

/** One titled column of a box: a grid, lines of text, or a value. */
export type Panel =
  | { kind: "grid"; title: string; matrix: ReadonlyGrid }
  | { kind: "text"; title: string; lines: string[] }
  | { kind: "value"; title: string; data: unknown };

const textMinimum = 40;
const titleMinimum = 32;
const panelGap = 3;

function textWidth(lines: readonly string[]): number {
  return Math.max(0, ...lines.map((line: string) => stringWidth(expand(line))));
}

function panelContent(panel: Panel): number {
  return panel.kind === "grid"
    ? gridWidth(panel.matrix)
    : textWidth(
        panel.kind === "text"
          ? panel.lines
          : valueLines(panel.data, Infinity, false),
      );
}

function panelNatural(panel: Panel): number {
  return Math.max(panelContent(panel), stringWidth(panel.title));
}

function panelMinimum(panel: Panel, available: number): number {
  const content: number = panelContent(panel);
  const body: number =
    panel.kind === "grid"
      ? content
      : Math.max(
          Math.min(content, textMinimum),
          panel.kind === "value" ? stateGridWidth(panel.data) : 0,
        );
  return Math.min(
    available,
    Math.max(body, Math.min(stringWidth(panel.title), titleMinimum)),
  );
}

function panelSpan(widths: readonly number[]): number {
  return widths.reduce(
    (sum: number, cell: number, index: number) =>
      sum + cell + (index > 0 ? panelGap : 0),
    0,
  );
}

function panelRows(panels: readonly Panel[], available: number): Panel[][] {
  const rows: Panel[][] = [];
  let used = 0;
  for (const panel of panels) {
    const minimum: number = panelMinimum(panel, available);
    if (rows.length > 0 && used + panelGap + minimum <= available) {
      rows[rows.length - 1].push(panel);
      used += panelGap + minimum;
    } else {
      rows.push([panel]);
      used = minimum;
    }
  }
  return rows;
}

function panelWidths(
  row: readonly Panel[],
  available: number,
  target: number,
): number[] {
  const naturals: number[] = row.map(panelNatural);
  const widths: number[] = row.map((panel: Panel) =>
    panelMinimum(panel, available),
  );
  let remaining: number = target - panelSpan(widths);
  while (remaining > 0) {
    const growable: number[] = widths.flatMap((cell: number, column: number) =>
      cell < naturals[column] ? [column] : [],
    );
    if (growable.length === 0) {
      break;
    }
    for (const column of growable.slice(0, remaining)) {
      widths[column] += 1;
      remaining -= 1;
    }
  }
  return widths;
}

function panelRules(widths: readonly number[]): number[] {
  return widths.map(
    (_, index: number) => panelSpan(widths.slice(0, index + 1)) + 2,
  );
}

function panelRule(
  inner: number,
  upper: readonly number[],
  lower: readonly number[],
  left: string,
  right: string,
): string {
  const line: string = Array.from(
    { length: inner + 2 },
    (_, offset: number) => {
      const above: boolean = upper.includes(offset);
      const below: boolean = lower.includes(offset);
      return above ? (below ? "┼" : "┴") : below ? "┬" : "─";
    },
  ).join("");
  return `  ${frame(left + line + right)}`;
}

function panelLines(
  widths: readonly number[],
  cells: readonly string[][],
  tty: boolean,
): string[] {
  const rules: number[] = panelRules(widths);
  const height: number = Math.max(1, ...cells.map((lines) => lines.length));
  return Array.from({ length: height }, (_, row: number) =>
    cells
      .map((lines: string[], index: number) => {
        const text: string = lines[row] ?? "";
        return tty
          ? ` ${text}\x1b[${rules[index] + 4}G${frame("│")}`
          : ` ${pad(text, widths[index])} ${frame("│")}`;
      })
      .join(""),
  ).map((line: string) => `  ${frame("│")}${line}`);
}

function panelWrap(text: string, columns: number): string[] {
  return wrap(text, columns).map((row: string, index: number) => {
    const space: number = row.indexOf(" ");
    return index > 0 &&
      space >= 0 &&
      stripVTControlCharacters(row.slice(0, space)) === ""
      ? row.slice(0, space) + row.slice(space + 1)
      : row;
  });
}

function panelHeading(title: string, columns: number): string[] {
  return panelWrap(stripVTControlCharacters(title), columns).map(
    (line: string) => styleText(["bold", "white"], line),
  );
}

function panelBody(panel: Panel, columns: number, colored: boolean): string[] {
  const lines: string[] =
    panel.kind === "grid"
      ? gridLines(panel.matrix, columns, colored)
      : panel.kind === "value"
        ? valueLines(panel.data, columns, colored)
        : panel.lines;
  return lines.flatMap((line: string) => panelWrap(line, columns));
}

/**
 * Prints groups of panels in one box, side by side. Each group starts a row,
 * and its panels move onto further rows of the same box only when the window
 * is too narrow for them.
 */
export function panels(title: string, groups: readonly Panel[][]): void {
  const available: number = width() - 4;
  const rows: Panel[][] = groups.flatMap((group: Panel[]) =>
    panelRows(group, available),
  );
  if (rows.length === 0) {
    return;
  }

  const inner: number = Math.max(
    Math.min(stringWidth(title), available),
    ...rows.map((row: Panel[]) =>
      panelSpan(panelWidths(row, available, available)),
    ),
  );
  const widths: number[][] = rows.map((row: Panel[]) => {
    const cells: number[] = panelWidths(row, available, inner);
    cells[cells.length - 1] += inner - panelSpan(cells);
    return cells;
  });
  const rules: number[][] = widths.map((cells: number[]) =>
    panelRules(cells).slice(0, -1),
  );
  const tty: boolean = process.stdout.isTTY === true;
  const colored: boolean = colors();

  const lines: string[] = [
    panelRule(inner, [], title === "" ? rules[0] : [], "┌", "┐"),
  ];
  if (title !== "") {
    lines.push(
      ...panelLines([inner], [panelHeading(title, inner)], tty),
      panelRule(inner, [], rules[0], "├", "┤"),
    );
  }
  rows.forEach((row: Panel[], index: number) => {
    const cells: number[] = widths[index];
    lines.push(
      ...panelLines(
        cells,
        row.map((panel: Panel, column: number) =>
          panelHeading(panel.title, cells[column]),
        ),
        tty,
      ),
      panelRule(inner, rules[index], rules[index], "├", "┤"),
      ...panelLines(
        cells,
        row.map((panel: Panel, column: number) =>
          panelBody(panel, cells[column], colored),
        ),
        tty,
      ),
      index + 1 < rows.length
        ? panelRule(inner, rules[index], rules[index + 1], "├", "┤")
        : panelRule(inner, rules[index], [], "└", "┘"),
    );
  });
  console.log(`\n${lines.join("\n")}`);
}
