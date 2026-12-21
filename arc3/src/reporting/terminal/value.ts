import { inspect, stripVTControlCharacters, styleText } from "node:util";
import { gridLines, gridWidth } from "./grid.ts";
import { width } from "./style.ts";

/** The property of an object state that shows as a colored matrix. */
export const stateGrid = "grid";

const gridMarker = "[Grid]";
const gridPlaceholder = { [inspect.custom]: (): string => gridMarker };

export function isGrid(value: unknown): value is number[][] {
  return (
    Array.isArray(value) &&
    value.every(
      (row: unknown) =>
        Array.isArray(row) &&
        row.every((cell: unknown) => typeof cell === "number"),
    )
  );
}

function stateMatrix(data: unknown): number[][] | undefined {
  if (typeof data !== "object" || data === null || Array.isArray(data)) {
    return undefined;
  }
  const value: unknown = Object.hasOwn(data, stateGrid)
    ? (data as Record<string, unknown>)[stateGrid]
    : undefined;
  return isGrid(value) ? value : undefined;
}

/** The width a state's grid needs, indented under its property name. */
export function stateGridWidth(data: unknown): number {
  const matrix: number[][] | undefined = stateMatrix(data);
  return matrix ? 4 + gridWidth(matrix) : 0;
}

/** Source code, or several snippets a blank line apart, as bright lines. */
export function codeLines(source: string | readonly string[]): string[] {
  const text: string =
    typeof source === "string" ? source : source.join("\n\n");
  return stripVTControlCharacters(text)
    .split("\n")
    .map((line: string) => styleText("whiteBright", line));
}

/**
 * A value as `inspect` prints it, one property per line, except that an
 * object state's grid shows as a colored matrix.
 */
export function valueLines(
  data: unknown,
  columns: number,
  colored: boolean,
): string[] {
  const matrix: number[][] | undefined = stateMatrix(data);
  const marked = `  ${stateGrid}: ${gridMarker}`;
  return inspect(
    matrix
      ? { ...(data as Record<string, unknown>), [stateGrid]: gridPlaceholder }
      : data,
    {
      colors: false,
      depth: null,
      compact: false,
      breakLength: Math.max(8, width() - 6),
      maxArrayLength: null,
      maxStringLength: null,
    },
  )
    .split("\n")
    .flatMap((line: string) =>
      matrix && (line === marked || line === `${marked},`)
        ? [
            styleText("whiteBright", `  ${stateGrid}:`),
            ...gridLines(matrix, columns - 4, colored).map(
              (row: string) => `    ${row}`,
            ),
          ]
        : [styleText("whiteBright", line)],
    );
}
