import { drawArrow, drawGrid, gridSize, type GridSize } from "./drawing.ts";
import type { PdfPage, Segment } from "./pdf/document.ts";
import { textWidth } from "./pdf/metrics.ts";
import type { CatalogPair } from "./schema.ts";
import { clamp, codeColumns, sum, wrapCode } from "./text.ts";
import {
  beside,
  box,
  code,
  colors,
  content,
  grid,
  instance,
  styles,
} from "./theme.ts";

/** One band of a box: its height, and how to draw it from its top left. */
export interface Row {
  readonly height: number;
  draw(page: PdfPage, x: number, y: number, width: number): void;
}

/** A drawing of a known size, placed by the row that holds it. */
interface Panel {
  readonly width: number;
  readonly height: number;
  draw(page: PdfPage, x: number, y: number): void;
}

/**
 * Source code as rows of at most `code.chunk` lines, so a long listing can
 * break across pages. A gutter labels the first row, as a declaration's
 * index does.
 */
export function codeRows(source: string, gutter?: string): Row[] {
  const offset: number = gutter === undefined ? 0 : code.gutterWidth;
  const columns: number = codeColumns(
    content.width - 2 * box.padding - offset,
    styles.code,
  );
  const lines: string[] = source
    .split("\n")
    .flatMap((line: string) =>
      wrapCode(line.replace(/\t/g, "    "), columns, code.hanging),
    );
  return Array.from(
    { length: Math.ceil(lines.length / code.chunk) },
    (_, chunk: number): Row => {
      const part: string[] = lines.slice(
        chunk * code.chunk,
        (chunk + 1) * code.chunk,
      );
      const height: number = part.length * code.leading + 2 * code.padding;
      return {
        height,
        draw: (page: PdfPage, x: number, y: number, width: number): void => {
          const baseline: number = y + code.padding + styles.code.size;
          page.rects([[x, y, width, height]], colors.codeFill);
          if (gutter !== undefined && chunk === 0) {
            page.text(x + box.padding, baseline, gutter, styles.gutter);
          }
          part.forEach((line: string, index: number) => {
            page.text(
              x + box.padding + offset,
              baseline + index * code.leading,
              line,
              styles.code,
            );
          });
        },
      };
    },
  );
}

/** One short value, such as the output canvas. */
export function valueRow(value: string): Row {
  return {
    height: code.valueHeight,
    draw: (page: PdfPage, x: number, y: number): void => {
      page.text(
        x + box.padding,
        y + (code.valueHeight + styles.value.size) / 2 - 1,
        value,
        styles.value,
      );
    },
  };
}

/** A pair's input and output grids, side by side under their labels. */
function gridsPanel(pair: CatalogPair): Panel {
  const input: GridSize = gridSize(pair.input_matrix);
  const output: GridSize = gridSize(pair.output_matrix);
  const available: number =
    content.width - 2 * box.padding - grid.arrow - 2 * box.panelGap;
  const cell: number = clamp(
    Math.min(
      available / Math.max(1, input.columns + output.columns),
      grid.heightMaximum / Math.max(1, input.rows, output.rows),
    ),
    grid.cellMinimum,
    grid.cellMaximum,
  );
  const inputLabel = `input_matrix ${input.rows}×${input.columns}`;
  const outputLabel = `output_matrix ${output.rows}×${output.columns}`;
  const inputWidth: number = Math.max(
    input.columns * cell,
    textWidth(inputLabel, styles.label),
  );
  const outputWidth: number = Math.max(
    output.columns * cell,
    textWidth(outputLabel, styles.label),
  );
  const grids: number = Math.max(1, input.rows, output.rows) * cell;
  const outputOffset: number = inputWidth + 2 * box.panelGap + grid.arrow;
  return {
    width: outputOffset + outputWidth,
    height: box.labelHeight + grids,
    draw: (page: PdfPage, x: number, y: number): void => {
      const top: number = y + box.labelHeight;
      const baseline: number = y + styles.label.size;
      page.text(x, baseline, inputLabel, styles.label);
      page.text(x + outputOffset, baseline, outputLabel, styles.label);
      drawGrid(page, x, top, pair.input_matrix, cell, true);
      drawArrow(
        page,
        x + inputWidth + box.panelGap,
        top + grids / 2,
        grid.arrow,
      );
      drawGrid(page, x + outputOffset, top, pair.output_matrix, cell, true);
    },
  };
}

/** Sets one line of an implementation, with the instance's name in bold. */
function drawImplementation(
  page: PdfPage,
  x: number,
  baseline: number,
  line: string,
  name: string,
): void {
  const bold: string = line.startsWith(name) ? name : "";
  page.text(x, baseline, bold, styles.name);
  page.text(
    x + textWidth(bold, styles.name),
    baseline,
    line.slice(bold.length),
    styles.implementation,
  );
}

/**
 * One row per instance of a pair: thumbnails of its input and output beside
 * its implementation. Every thumbnail of the pair shares one cell size.
 */
function instancePanels(
  pair: CatalogPair,
  width: number,
): { columns: number; panels: Row[] } {
  const inputs: GridSize[] = pair.instances.map(({ input_instance_matrix }) =>
    gridSize(input_instance_matrix),
  );
  const outputs: GridSize[] = pair.instances.map(({ output_instance_matrix }) =>
    gridSize(output_instance_matrix),
  );
  const extent: number = Math.max(
    1,
    ...[...inputs, ...outputs].flatMap(({ rows, columns }: GridSize) => [
      rows,
      columns,
    ]),
  );
  const cell: number = clamp(
    instance.extent / extent,
    instance.cellMinimum,
    instance.cellMaximum,
  );
  const inputWidth: number =
    Math.max(0, ...inputs.map(({ columns }: GridSize) => columns)) * cell;
  const outputWidth: number =
    Math.max(0, ...outputs.map(({ columns }: GridSize) => columns)) * cell;
  const arrowOffset: number = box.padding + inputWidth + box.panelGap;
  const outputOffset: number = arrowOffset + instance.arrow + box.panelGap;
  const textOffset: number = outputOffset + outputWidth + 2 * box.panelGap;
  const columns: number = codeColumns(
    width - textOffset - box.padding,
    styles.implementation,
  );
  const panels: Row[] = pair.instances.map((entry, index: number): Row => {
    const lines: string[] = wrapCode(
      entry.implementation,
      columns,
      instance.hanging,
    );
    const thumbnails: number =
      Math.max(1, inputs[index].rows, outputs[index].rows) * cell;
    return {
      height:
        Math.max(thumbnails, lines.length * instance.leading) +
        2 * instance.padding,
      draw: (page: PdfPage, x: number, y: number): void => {
        const top: number = y + instance.padding;
        const baseline: number = top + styles.implementation.size;
        drawGrid(
          page,
          x + box.padding,
          top,
          entry.input_instance_matrix,
          cell,
          false,
        );
        drawArrow(page, x + arrowOffset, top + thumbnails / 2, instance.arrow);
        drawGrid(
          page,
          x + outputOffset,
          top,
          entry.output_instance_matrix,
          cell,
          false,
        );
        lines.forEach((line: string, position: number) => {
          drawImplementation(
            page,
            x + textOffset,
            baseline + position * instance.leading,
            line,
            entry.instance_name,
          );
        });
      },
    };
  });
  return { columns, panels };
}

/**
 * The pair as one row, its instances to the right of its grids, when the
 * grids are narrow and the instances stay readable there.
 */
function besideRow(pair: CatalogPair, grids: Panel): Row | undefined {
  const left: number = grids.width + 2 * box.padding;
  if (left > content.width * beside.share) {
    return undefined;
  }
  const { columns, panels } = instancePanels(pair, content.width - left);
  const instances: number = sum(panels.map(({ height }: Row) => height));
  if (
    panels.length === 0 ||
    columns < beside.columns ||
    instances > beside.heightMaximum
  ) {
    return undefined;
  }
  const height: number = Math.max(grids.height + 2 * box.padding, instances);
  return {
    height,
    draw: (page: PdfPage, x: number, y: number, width: number): void => {
      grids.draw(page, x + box.padding, y + box.padding);
      const separators: Segment[] = [[x + left, y, x + left, y + height]];
      let top: number = y;
      panels.forEach((panel: Row, index: number) => {
        panel.draw(page, x + left, top, width - left);
        top += panel.height;
        if (index + 1 < panels.length) {
          separators.push([x + left, top, x + width, top]);
        }
      });
      page.lines(separators, colors.rule, 0.5);
    },
  };
}

/** The rows of a pair's box: its grids, then its instances. */
export function pairRows(pair: CatalogPair): Row[] {
  const grids: Panel = gridsPanel(pair);
  const row: Row | undefined = besideRow(pair, grids);
  if (row !== undefined) {
    return [row];
  }
  return [
    {
      height: grids.height + 2 * box.padding,
      draw: (page: PdfPage, x: number, y: number): void => {
        grids.draw(page, x + box.padding, y + box.padding);
      },
    },
    ...instancePanels(pair, content.width).panels,
  ];
}
