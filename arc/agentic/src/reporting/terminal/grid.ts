import { styleText } from "node:util";
import stringWidth from "string-width";
import type { ReadonlyGrid } from "../../domain/matrix.ts";
import { bright, palette, type Rgb } from "../../domain/palette.ts";

function cell(value: number, colored: boolean): string {
  const text = `${String(value).padStart(2)} `;
  const color: Rgb | undefined = palette[value];
  if (!colored || !color) {
    return text;
  }
  const [red, green, blue] = color;
  const foreground: number = bright(color) ? 30 : 97;
  return `\x1b[48;2;${red};${green};${blue}m\x1b[${foreground}m${text}\x1b[0m`;
}

/** The columns from start to end of a matrix, under a row of column numbers. */
export function matrixLines(
  matrix: ReadonlyGrid,
  start: number,
  end: number,
  colored: boolean,
): string[] {
  if (matrix.length === 0 || start === end) {
    return [styleText("gray", "(empty)")];
  }
  const rowWidth: number = String(matrix.length - 1).length;
  const axis: string =
    " ".repeat(rowWidth + 2) +
    Array.from({ length: end - start }, (_, index: number) =>
      `${start + index}`.padStart(2).concat(" "),
    ).join("");
  return [
    styleText("gray", axis),
    ...matrix.map(
      (row, index: number) =>
        styleText("gray", `${String(index).padStart(rowWidth)}  `) +
        row
          .slice(start, end)
          .map((value: number) => cell(value, colored))
          .join(""),
    ),
  ];
}

const compass: readonly string[] = [
  "⬆️",
  "↗️",
  "➡️",
  "↘️",
  "⬇️",
  "↙️",
  "⬅️",
  "↖️",
];

/** An orientation as a direction emoji and its degrees, when it is a number. */
export function orientation(degrees: unknown): string | undefined {
  if (typeof degrees !== "number" || !Number.isFinite(degrees)) {
    return undefined;
  }
  const turn: number = ((degrees % 360) + 360) % 360;
  const direction: string | undefined = compass[turn / 45];
  return `${direction ?? "🧭"} ${degrees}°`;
}

export function columnsOf(matrix: ReadonlyGrid): number {
  return Math.max(0, ...matrix.map((row) => row.length));
}

/** The display width of a matrix with its row numbers. */
export function gridWidth(matrix: ReadonlyGrid): number {
  const rows: number = matrix.length;
  const columns: number = columnsOf(matrix);
  return rows === 0 || columns === 0
    ? stringWidth("(empty)")
    : String(rows - 1).length + 2 + columns * 3;
}

/**
 * A matrix as lines that fit the available width: one section when it fits,
 * otherwise one section per run of columns, each under a `Columns` label.
 */
export function gridLines(
  matrix: ReadonlyGrid,
  available: number,
  colored: boolean,
): string[] {
  const rows: number = matrix.length;
  const columns: number = columnsOf(matrix);
  if (rows === 0 || columns === 0) {
    return [styleText("gray", "(empty)")];
  }
  const chunk: number = Math.max(
    1,
    Math.floor((available - String(rows - 1).length - 2) / 3),
  );
  if (columns <= chunk) {
    return matrixLines(matrix, 0, columns, colored);
  }
  return Array.from(
    { length: Math.ceil(columns / chunk) },
    (_, index: number) => {
      const start: number = index * chunk;
      const end: number = Math.min(columns, start + chunk);
      return [
        ...(index > 0 ? [""] : []),
        styleText("gray", `Columns ${start}–${end - 1}`),
        "",
        ...matrixLines(matrix, start, end, colored),
      ];
    },
  ).flat();
}
