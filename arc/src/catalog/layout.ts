import { drawRight } from "./drawing.ts";
import type { PdfDocument, PdfPage, Segment } from "./pdf/document.ts";
import type { Row } from "./rows.ts";
import { sum } from "./text.ts";
import { box, colors, content, page as sheet, styles } from "./theme.ts";

/**
 * Where the next box goes: the page being filled and the height reached on
 * it. Every page belongs to a section, which its header names.
 */
export class Layout {
  /** The section of each page, by page index. */
  readonly sections: string[] = [];
  y: number = sheet.top;
  private current: PdfPage | undefined;

  constructor(readonly doc: PdfDocument) {}

  /** The page being filled. */
  get page(): PdfPage {
    if (!this.current) {
      throw new Error("The catalog has no page yet");
    }
    return this.current;
  }

  /** Starts a page of a section and returns its index. */
  newPage(section: string): number {
    this.current = this.doc.addPage();
    this.sections.push(section);
    this.y = sheet.top;
    return this.doc.pages.length - 1;
  }

  /**
   * Places a titled box of rows at the height reached. A box that fits on a
   * page of its own moves there whole; a taller one breaks between rows, and
   * each further part is titled as a continuation.
   */
  placeBox(title: string, aside: string, rows: readonly Row[]): void {
    const section: string = this.sections[this.sections.length - 1];
    const total: number = box.titleHeight + heightOf(rows);
    if (this.y + total > sheet.bottom && total <= sheet.bottom - sheet.top) {
      this.newPage(section);
    }
    let remaining: readonly Row[] = rows;
    let heading: string = title;
    while (remaining.length > 0) {
      let used = 0;
      let count = 0;
      while (
        count < remaining.length &&
        this.y + box.titleHeight + used + remaining[count].height <=
          sheet.bottom
      ) {
        used += remaining[count].height;
        count += 1;
      }
      if (count === 0 && this.y > sheet.top) {
        this.newPage(section);
        continue;
      }
      const part: readonly Row[] = remaining.slice(0, Math.max(1, count));
      this.y += drawBox(this.page, this.y, heading, aside, part);
      this.y += box.gap;
      remaining = remaining.slice(part.length);
      heading = `${title} (continued)`;
      if (remaining.length > 0) {
        this.newPage(section);
      }
    }
  }
}

function heightOf(rows: readonly Row[]): number {
  return sum(rows.map(({ height }: Row) => height));
}

/** Draws a box at a height: its title bar, its rows and its frame. */
function drawBox(
  page: PdfPage,
  y: number,
  title: string,
  aside: string,
  rows: readonly Row[],
): number {
  const height: number = box.titleHeight + heightOf(rows);
  const baseline: number = y + box.titleBaseline;
  page.rects(
    [[content.left, y, content.width, box.titleHeight]],
    colors.titleFill,
  );
  page.text(content.left + box.padding, baseline, title, styles.box);
  drawRight(page, content.right - box.padding, baseline, aside, styles.note);
  let top: number = y + box.titleHeight;
  const separators: Segment[] = [[content.left, top, content.right, top]];
  rows.forEach((row: Row, index: number) => {
    row.draw(page, content.left, top, content.width);
    top += row.height;
    if (index + 1 < rows.length) {
      separators.push([content.left, top, content.right, top]);
    }
  });
  page.lines(separators, colors.rule, 0.5);
  page.frame([content.left, y, content.width, height], colors.rule, 0.6);
  return height;
}
