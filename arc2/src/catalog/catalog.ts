import { palette } from "../domain/palette.ts";
import { drawColor, drawDigit, drawRight } from "./drawing.ts";
import { Layout } from "./layout.ts";
import { PdfDocument, type Area, type PdfPage } from "./pdf/document.ts";
import { codeRows, pairRows, valueRow } from "./rows.ts";
import type { CatalogDataset, CatalogEntry } from "./schema.ts";
import { plural, sum, wrapText } from "./text.ts";
import {
  colors,
  content,
  contents,
  page as sheet,
  styles,
  swatch,
} from "./theme.ts";

const TITLE = "Nucleoid ARC instruction datasets";

const INTRODUCTION: readonly string[] = [
  "Every JSON instruction dataset in arc/src/dataset, in the filename order in which document() reads them for the solver's few-shot examples. Generated from the dataset files by bun run dataset:pdf in arc/; regenerate it whenever a dataset changes instead of editing it.",
  "Each dataset shows its class_declaration, its declarations and its output_canvas, then one box per pair in dataset order: the pair's input_matrix and output_matrix, followed by one row per instance with its input_instance_matrix, its output_instance_matrix and its implementation. Sizes read rows×columns, and cells show colors 0 to 9 in the solver's terminal palette.",
];

/** The footer of every page: where the catalog is kept. */
const FOOTER = "arc/dataset.pdf";

/** Where a dataset's line in the table of contents goes. */
interface Slot {
  readonly page: number;
  readonly y: number;
}

/** A finished catalog: the PDF file and how many pages it has. */
export interface Catalog {
  readonly bytes: Buffer;
  readonly pages: number;
}

/** The ARC puzzle a dataset file annotates; a genesis dataset has none. */
function puzzleOf(file: string): string | undefined {
  return /^dataset\.([0-9a-f]{8})\.json$/.exec(file.toLowerCase())?.[1];
}

function instanceCount(dataset: CatalogDataset): number {
  return sum(dataset.dataset.map(({ instances }) => instances.length));
}

/** A dataset from the top of a new page; returns the index of that page. */
function renderDataset(
  layout: Layout,
  { file, dataset }: CatalogEntry,
): number {
  const page: number = layout.newPage(file);
  layout.doc.bookmark(file, { page, y: 0 });
  const puzzle: string | undefined = puzzleOf(file);
  const summary: string = [
    puzzle === undefined ? "Genesis dataset" : `Puzzle ${puzzle}`,
    plural(dataset.dataset.length, "pair"),
    plural(instanceCount(dataset), "instance"),
  ].join("  ·  ");
  layout.page.text(content.left, layout.y + 14, file, styles.heading);
  layout.page.text(content.left, layout.y + 28, summary, styles.summary);
  layout.y += 40;

  layout.placeBox("class_declaration", "", codeRows(dataset.class_declaration));
  layout.placeBox(
    "declarations",
    plural(dataset.declarations.length, "declaration"),
    dataset.declarations.flatMap((declaration: string, index: number) =>
      codeRows(declaration, String(index)),
    ),
  );
  layout.placeBox("output_canvas", "", [valueRow(dataset.output_canvas)]);
  dataset.dataset.forEach((pair, index: number) => {
    layout.placeBox(
      `Pair ${index + 1}`,
      plural(pair.instances.length, "instance"),
      pairRows(pair),
    );
  });
  return page;
}

/** The legend of the ten colors, each with its number. */
function drawSwatches(page: PdfPage, y: number): void {
  page.text(content.left, y + 10, "Colors", styles.box);
  palette.forEach((_, value: number) => {
    const x: number = content.left + 40 + value * (swatch.size + swatch.gap);
    const area: Area = [x, y, swatch.size, swatch.size];
    drawColor(page, area, value);
    page.frame(area, colors.gridLine, 0.4);
    drawDigit(page, x, y, swatch.size, value);
  });
}

/** The column titles of the table of contents; returns where its rows start. */
function contentsHeader(page: PdfPage, y: number): number {
  const baseline: number = y + 10;
  const { columns } = contents;
  page.text(columns.dataset, baseline, "Dataset", styles.column);
  page.text(columns.canvas, baseline, "output_canvas", styles.column);
  drawRight(page, columns.pairs, baseline, "Pairs", styles.column);
  drawRight(page, columns.instances, baseline, "Instances", styles.column);
  drawRight(page, columns.page, baseline, "Page", styles.column);
  page.lines([[content.left, y + 14, content.right, y + 14]], colors.rule, 0.6);
  return y + 16;
}

/**
 * The opening pages: the title, the introduction, the totals, the colors and
 * room for one line per dataset. The lines are filled in once every dataset
 * has been laid out and its page is known.
 */
function reserveContents(
  layout: Layout,
  entries: readonly CatalogEntry[],
): Slot[] {
  const first: number = layout.newPage("Contents");
  layout.doc.bookmark("Contents", { page: first, y: 0 });
  const page: PdfPage = layout.page;
  let y: number = sheet.top;
  page.text(content.left, y + 18, TITLE, styles.title);
  y += 32;
  for (const paragraph of INTRODUCTION) {
    for (const line of wrapText(paragraph, styles.body, content.width)) {
      page.text(content.left, y + 9, line, styles.body);
      y += 12;
    }
    y += 5;
  }
  const datasets: CatalogDataset[] = entries.map(({ dataset }) => dataset);
  const totals: string = [
    plural(datasets.length, "dataset"),
    plural(sum(datasets.map(({ dataset }) => dataset.length)), "pair"),
    plural(sum(datasets.map(instanceCount)), "instance"),
  ].join("  ·  ");
  page.text(content.left, y + 9, totals, styles.total);
  y += 22;
  drawSwatches(page, y);
  y = contentsHeader(page, y + swatch.size + 16);

  const slots: Slot[] = [];
  let current: number = first;
  for (const _ of entries) {
    if (y + contents.row > sheet.bottom) {
      current = layout.newPage("Contents");
      y = contentsHeader(layout.page, sheet.top);
    }
    slots.push({ page: current, y });
    y += contents.row;
  }
  return slots;
}

/** Writes each dataset's line of the table of contents and links it to its page. */
function fillContents(
  layout: Layout,
  entries: readonly CatalogEntry[],
  slots: readonly Slot[],
  starts: readonly number[],
): void {
  const { columns } = contents;
  entries.forEach(({ file, dataset }: CatalogEntry, index: number) => {
    const { page: number, y } = slots[index];
    const page: PdfPage = layout.doc.pages[number];
    const baseline: number = y + 9.5;
    const row: Area = [content.left, y, content.width, contents.row];
    if (index % 2 === 1) {
      page.rects([row], colors.stripeFill);
    }
    page.text(columns.dataset, baseline, file, styles.file);
    page.text(columns.canvas, baseline, dataset.output_canvas, styles.file);
    const counts: readonly (readonly [right: number, count: number])[] = [
      [columns.pairs, dataset.dataset.length],
      [columns.instances, instanceCount(dataset)],
      [columns.page, starts[index] + 1],
    ];
    for (const [right, count] of counts) {
      drawRight(page, right, baseline, String(count), styles.count);
    }
    page.link(row, { page: starts[index], y: 0 });
  });
}

/** The header of every page but the first, and the footer of every page. */
function decorate(layout: Layout): void {
  const total: number = layout.doc.pages.length;
  layout.doc.pages.forEach((page: PdfPage, index: number) => {
    if (index > 0) {
      const section: string = layout.sections[index];
      page.text(content.left, sheet.headerBaseline, TITLE, styles.note);
      drawRight(
        page,
        content.right,
        sheet.headerBaseline,
        section,
        styles.note,
      );
      page.lines(
        [[content.left, sheet.headerRule, content.right, sheet.headerRule]],
        colors.rule,
        0.5,
      );
    }
    const footer = `Page ${index + 1} of ${total}`;
    page.text(content.left, sheet.footerBaseline, FOOTER, styles.note);
    drawRight(page, content.right, sheet.footerBaseline, footer, styles.note);
  });
}

/**
 * Lays out every instruction dataset for reading: a table of contents, then
 * each dataset's class declaration, declarations and output canvas, and each
 * pair's grids with every instance's masks and implementation.
 */
export function buildCatalog(entries: readonly CatalogEntry[]): Catalog {
  const layout = new Layout(new PdfDocument(sheet.width, sheet.height, TITLE));
  const slots: Slot[] = reserveContents(layout, entries);
  const starts: number[] = entries.map((entry: CatalogEntry) =>
    renderDataset(layout, entry),
  );
  fillContents(layout, entries, slots, starts);
  decorate(layout);
  return { bytes: layout.doc.bytes(), pages: layout.doc.pages.length };
}
