import type { ReadonlyGrid } from "../domain/matrix.ts";
import { bright, palette, type Rgb } from "../domain/palette.ts";
import type { Area, PdfPage } from "./pdf/document.ts";
import { textWidth, type TextStyle } from "./pdf/metrics.ts";
import { colors, grid, styles } from "./theme.ts";

/** The rows of a grid and the columns of its longest row. */
export interface GridSize {
  readonly rows: number;
  readonly columns: number;
}

export function gridSize(matrix: ReadonlyGrid): GridSize {
  return {
    rows: matrix.length,
    columns: Math.max(0, ...matrix.map((row) => row.length)),
  };
}

function colorOf(value: number): Rgb {
  return palette[value] ?? colors.white;
}

/** The style of a color number: half its cell, light on dark and dark on light. */
function digitStyle(value: number, cell: number): TextStyle {
  return {
    font: "sans_bold",
    size: cell * 0.5,
    color: bright(colorOf(value)) ? colors.black : colors.white,
  };
}

/** Centers a color's number in its cell. */
export function drawDigit(
  page: PdfPage,
  x: number,
  y: number,
  cell: number,
  value: number,
): void {
  const text = String(value);
  const style: TextStyle = digitStyle(value, cell);
  page.text(
    x + (cell - textWidth(text, style)) / 2,
    y + cell / 2 + style.size * 0.36,
    text,
    style,
  );
}

/** Fills a rectangle with the color of an ARC color ID. */
export function drawColor(page: PdfPage, area: Area, value: number): void {
  page.rects([area], colorOf(value));
}

/**
 * Draws a grid with its top left corner at x and y: the background, the
 * cells of each color, the lines between them and, where the cells are large
 * enough, their color numbers.
 */
export function drawGrid(
  page: PdfPage,
  x: number,
  y: number,
  matrix: ReadonlyGrid,
  cell: number,
  digits: boolean,
): void {
  const { rows, columns } = gridSize(matrix);
  if (rows === 0 || columns === 0) {
    page.text(x, y + styles.label.size, "(empty)", styles.label);
    return;
  }
  const width: number = columns * cell;
  const height: number = rows * cell;
  page.rects([[x, y, width, height]], colorOf(0));

  const cells = new Map<number, Area[]>();
  matrix.forEach((row, r: number) => {
    row.forEach((value: number, c: number) => {
      if (value !== 0) {
        const areas: Area[] = cells.get(value) ?? [];
        areas.push([x + c * cell, y + r * cell, cell, cell]);
        cells.set(value, areas);
      }
    });
  });
  for (const [value, areas] of cells) {
    page.rects(areas, colorOf(value));
  }

  page.lines(
    [
      ...Array.from(
        { length: rows + 1 },
        (_, r: number) => [x, y + r * cell, x + width, y + r * cell] as const,
      ),
      ...Array.from(
        { length: columns + 1 },
        (_, c: number) => [x + c * cell, y, x + c * cell, y + height] as const,
      ),
    ],
    colors.gridLine,
    cell >= 8 ? 0.4 : 0.25,
  );

  if (digits && cell >= grid.digitCellMinimum) {
    for (const [value, areas] of cells) {
      for (const [left, top] of areas) {
        drawDigit(page, left, top, cell, value);
      }
    }
  }
}

/** Draws an arrow pointing right, from x along the height y. */
export function drawArrow(
  page: PdfPage,
  x: number,
  y: number,
  width: number,
): void {
  page.lines([[x, y, x + width - 4, y]], colors.muted, 0.8);
  page.polygon(
    [
      [x + width, y],
      [x + width - 5, y - 2.8],
      [x + width - 5, y + 2.8],
    ],
    colors.muted,
  );
}

/** Sets text so that it ends at the right edge. */
export function drawRight(
  page: PdfPage,
  right: number,
  baseline: number,
  text: string,
  style: TextStyle,
): void {
  page.text(right - textWidth(text, style), baseline, text, style);
}
