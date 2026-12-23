import { inspect, stripVTControlCharacters, styleText } from "node:util";
import stringWidth from "string-width";
import { block } from "./box.ts";
import { gridLines, gridWidth, orientation } from "./grid.ts";
import { colors, frame, pad, width, wrap } from "./style.ts";
import { isGrid, stateGrid } from "./value.ts";

export type TableRow = Readonly<Record<string, unknown>>;

const gridColumns: readonly string[] = [stateGrid, "expected", "found"];

/**
 * Text that a table shows as it is. A plain string is shown as the value it
 * is, in quotes.
 */
export class Label {
  constructor(private readonly text: string) {}

  [inspect.custom](): string {
    return this.text;
  }
}

interface TableCell {
  natural: number;
  minimum: number;
  floor: number;
  lines: (columns: number) => string[];
}

function span(widths: readonly number[]): number {
  return widths.reduce((sum: number, cell: number) => sum + cell + 1, -1);
}

function minimumWidth(text: string): number {
  return Array.from(stripVTControlCharacters(text)).reduce(
    (minimum: number, character: string) =>
      Math.max(minimum, stringWidth(character)),
    1,
  );
}

function tableRule(
  widths: readonly number[],
  left: string,
  joint: string,
  right: string,
): string {
  return `  ${frame(
    left + widths.map((cell: number) => "─".repeat(cell)).join(joint) + right,
  )}`;
}

function textCell(text: string): TableCell {
  const minimum: number = minimumWidth(text);
  return {
    natural: stringWidth(text),
    minimum,
    floor: minimum,
    lines: (columns: number) => wrap(text, columns),
  };
}

function gridCell(matrix: number[][], colored: boolean): TableCell {
  const content: number = gridWidth(matrix);
  return {
    natural: content,
    minimum: content,
    floor: gridWidth(matrix.map((row) => row.slice(0, 1))),
    lines: (columns: number) =>
      gridLines(matrix, columns, colored).flatMap((line: string) =>
        wrap(line, columns),
      ),
  };
}

function tableRow(
  widths: readonly number[],
  cells: readonly TableCell[],
): string[] {
  const lines: string[][] = cells.map((cell: TableCell, index: number) =>
    cell.lines(widths[index]),
  );
  const height: number = Math.max(...lines.map((cell) => cell.length));
  return Array.from(
    { length: height },
    (_, line: number) =>
      `  ${frame("│")}${lines
        .map((cell, index: number) => pad(cell[line] ?? "", widths[index]))
        .join(frame("│"))}${frame("│")}`,
  );
}

function tableValue(column: string, value: unknown): string {
  const formatted: string =
    (column === "orientation" ? orientation(value) : undefined) ??
    inspect(value, {
      colors: false,
      depth: null,
      compact: true,
      breakLength: Infinity,
      maxArrayLength: null,
      maxStringLength: null,
    });
  return column === "time" ? `⏱️ ${formatted}` : formatted;
}

function tableCell(column: string, row: TableRow, colored: boolean): TableCell {
  if (!Object.hasOwn(row, column)) {
    return textCell(styleText("gray", "—"));
  }
  const value: unknown = row[column];
  return gridColumns.includes(column) && isGrid(value)
    ? gridCell(value, colored)
    : textCell(styleText("whiteBright", tableValue(column, value)));
}

/**
 * Prints rows as a table under a heading, one column per name. Columns shrink
 * to fit the window, a grid cell breaking into runs of columns, and rows that
 * span several lines are ruled apart.
 */
export function table(
  heading: string,
  columns: readonly string[],
  rows: readonly TableRow[],
): void {
  if (rows.length === 0) {
    block(heading, [styleText("gray", "(empty)")]);
    return;
  }

  const colored: boolean = colors();
  const header: TableCell[] = columns.map((column: string) =>
    textCell(styleText(["bold", "white"], column)),
  );
  const body: TableCell[][] = rows.map((row: TableRow) =>
    columns.map((column: string) => tableCell(column, row, colored)),
  );
  const content: TableCell[][] = [header, ...body];
  const natural: number[] = columns.map((_, column: number) =>
    Math.max(...content.map((cells) => cells[column].natural)),
  );
  const widths: number[] = columns.map((_, column: number) =>
    Math.max(...content.map((cells) => cells[column].minimum)),
  );
  const floors: number[] = columns.map((_, column: number) =>
    Math.max(...content.map((cells) => cells[column].floor)),
  );
  let excess: number = span(widths) - (width() - 2);
  for (const column of widths.keys()) {
    const shrink: number = Math.max(
      0,
      Math.min(excess, widths[column] - floors[column]),
    );
    widths[column] -= shrink;
    excess -= shrink;
  }
  const inner: number = Math.max(
    span(widths),
    Math.min(width() - 2, Math.max(span(natural), stringWidth(heading) + 2)),
  );
  let remaining: number = inner - span(widths);
  while (remaining > 0) {
    const growable: number[] = widths.flatMap((cell: number, column: number) =>
      cell < natural[column] ? [column] : [],
    );
    if (growable.length === 0) {
      break;
    }
    for (const column of growable.slice(0, remaining)) {
      widths[column] += 1;
      remaining -= 1;
    }
  }
  widths[widths.length - 1] += remaining;

  const titleWidth: number = span(widths) - 2;
  console.log(`\n  ${frame(`┌${"─".repeat(titleWidth + 2)}┐`)}`);
  for (const line of wrap(stripVTControlCharacters(heading), titleWidth)) {
    console.log(
      `  ${frame("│")} ${pad(
        styleText(["bold", "white"], line),
        titleWidth,
      )} ${frame("│")}`,
    );
  }
  console.log(tableRule(widths, "├", "┬", "┤"));
  for (const line of tableRow(widths, header)) {
    console.log(line);
  }
  console.log(tableRule(widths, "├", "┼", "┤"));
  const records: string[][] = body.map((cells: TableCell[]) =>
    tableRow(widths, cells),
  );
  const ruled: boolean = records.some((lines: string[]) => lines.length > 1);
  records.forEach((lines: string[], index: number) => {
    if (ruled && index > 0) {
      console.log(tableRule(widths, "├", "┼", "┤"));
    }
    for (const line of lines) {
      console.log(line);
    }
  });
  console.log(tableRule(widths, "└", "┴", "┘"));
}
