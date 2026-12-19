import { deflateSync } from "node:zlib";
import type { Rgb } from "../../domain/palette.ts";
import { BASE_FONTS, FONTS, literal, type TextStyle } from "./metrics.ts";

/** A rectangle: its left, its top, its width and its height. */
export type Area = readonly [
  x: number,
  y: number,
  width: number,
  height: number,
];

/** A line from one point to another. */
export type Segment = readonly [x1: number, y1: number, x2: number, y2: number];

export type Point = readonly [x: number, y: number];

/** A place in the document: a page by its index and a height on it. */
export interface Target {
  readonly page: number;
  readonly y: number;
}

interface Link {
  readonly area: Area;
  readonly target: Target;
}

interface Bookmark {
  readonly title: string;
  readonly target: Target;
}

/** The object numbers of one page: itself, its content and its links. */
interface PageNumbers {
  readonly page: number;
  readonly content: number;
  readonly links: readonly number[];
}

function format(value: number): string {
  const rounded: number = Math.round(value * 100) / 100;
  return Object.is(rounded, -0) ? "0" : String(rounded);
}

function channels(color: Rgb): string {
  return color
    .map((channel: number) => String(Math.round((channel / 255) * 1000) / 1000))
    .join(" ");
}

function latin1(text: string): Buffer {
  return Buffer.from(text, "latin1");
}

function reference(object: number): string {
  return `${object} 0 R`;
}

/**
 * One page, drawn with the origin at the top left and y growing downward. It
 * remembers the colors and the line width in force, so a drawing sets them
 * only when they change.
 */
export class PdfPage {
  readonly operations: string[] = [];
  readonly links: Link[] = [];
  private fillColor = "";
  private strokeColor = "";
  private lineWidth = "";

  constructor(private readonly height: number) {}

  /** Fills rectangles with one color. */
  rects(areas: readonly Area[], color: Rgb): void {
    if (areas.length > 0) {
      this.fill(color);
      const path: string = areas
        .map((area: Area) => this.rectangle(area))
        .join(" ");
      this.operations.push(`${path} f`);
    }
  }

  /** Outlines one rectangle. */
  frame(area: Area, color: Rgb, lineWidth: number): void {
    this.stroke(color, lineWidth);
    this.operations.push(`${this.rectangle(area)} S`);
  }

  lines(segments: readonly Segment[], color: Rgb, lineWidth: number): void {
    if (segments.length > 0) {
      this.stroke(color, lineWidth);
      const path: string = segments
        .map(
          ([x1, y1, x2, y2]: Segment) =>
            `${this.point(x1, y1)} m ${this.point(x2, y2)} l`,
        )
        .join(" ");
      this.operations.push(`${path} S`);
    }
  }

  /** Fills the closed shape through the points. */
  polygon(points: readonly Point[], color: Rgb): void {
    this.fill(color);
    const path: string = points
      .map(
        ([x, y]: Point, index: number) =>
          `${this.point(x, y)} ${index === 0 ? "m" : "l"}`,
      )
      .join(" ");
    this.operations.push(`${path} h f`);
  }

  /** Sets text from x, on its baseline. */
  text(
    x: number,
    baseline: number,
    content: string,
    { font, size, color }: TextStyle,
  ): void {
    if (content !== "") {
      this.fill(color);
      this.operations.push(
        `BT /F${FONTS.indexOf(font) + 1} ${format(size)} Tf ${this.point(
          x,
          baseline,
        )} Td (${literal(content)}) Tj ET`,
      );
    }
  }

  /** Makes an area of the page jump to a place in the document. */
  link(area: Area, target: Target): void {
    this.links.push({ area, target });
  }

  private point(x: number, y: number): string {
    return `${format(x)} ${format(this.height - y)}`;
  }

  private rectangle([x, y, width, height]: Area): string {
    return `${this.point(x, y + height)} ${format(width)} ${format(height)} re`;
  }

  private fill(color: Rgb): void {
    const value: string = channels(color);
    if (value !== this.fillColor) {
      this.fillColor = value;
      this.operations.push(`${value} rg`);
    }
  }

  private stroke(color: Rgb, width: number): void {
    const value: string = channels(color);
    if (value !== this.strokeColor) {
      this.strokeColor = value;
      this.operations.push(`${value} RG`);
    }
    const line: string = format(width);
    if (line !== this.lineWidth) {
      this.lineWidth = line;
      this.operations.push(`${line} w`);
    }
  }
}

/**
 * A document of pages in the standard Helvetica and Courier fonts, with an
 * outline of bookmarks. It writes no dates or random identifiers, so equal
 * content gives equal bytes.
 */
export class PdfDocument {
  readonly pages: PdfPage[] = [];
  private readonly bookmarks: Bookmark[] = [];

  constructor(
    private readonly width: number,
    private readonly height: number,
    private readonly title: string,
  ) {}

  addPage(): PdfPage {
    const page = new PdfPage(this.height);
    this.pages.push(page);
    return page;
  }

  /** Adds an entry to the outline. */
  bookmark(title: string, target: Target): void {
    this.bookmarks.push({ title, target });
  }

  /** The document as a PDF file. */
  bytes(): Buffer {
    const firstFont = 4;
    let next: number = firstFont + FONTS.length;
    const numbers: PageNumbers[] = this.pages.map((page: PdfPage) => ({
      page: next++,
      content: next++,
      links: page.links.map(() => next++),
    }));
    const outline: number = next++;
    const items: number[] = this.bookmarks.map(() => next++);

    const bodies = new Map<number, Buffer>();
    const put = (object: number, body: string): void => {
      bodies.set(object, latin1(body));
    };
    const destination = ({ page, y }: Target): string =>
      `[${reference(numbers[page].page)} /XYZ 0 ${format(this.height - y)} 0]`;

    put(
      1,
      `<< /Type /Catalog /Pages 2 0 R /Outlines ${reference(
        outline,
      )} /PageMode /UseOutlines >>`,
    );
    put(
      2,
      `<< /Type /Pages /Kids [${numbers
        .map(({ page }: PageNumbers) => reference(page))
        .join(" ")}] /Count ${numbers.length} >>`,
    );
    put(3, `<< /Title (${literal(this.title)}) /Creator (Nucleoid ARC) >>`);
    FONTS.forEach((font, index: number) => {
      put(
        firstFont + index,
        `<< /Type /Font /Subtype /Type1 /BaseFont /${BASE_FONTS[font]} /Encoding /WinAnsiEncoding >>`,
      );
    });
    const resources = `<< /Font << ${FONTS.map(
      (_, index: number) => `/F${index + 1} ${reference(firstFont + index)}`,
    ).join(" ")} >> >>`;

    this.pages.forEach((page: PdfPage, index: number) => {
      const { page: object, content, links } = numbers[index];
      const annotations: string =
        links.length > 0 ? ` /Annots [${links.map(reference).join(" ")}]` : "";
      put(
        object,
        `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${format(
          this.width,
        )} ${format(this.height)}] /Resources ${resources} /Contents ${reference(
          content,
        )}${annotations} >>`,
      );
      bodies.set(content, stream(page.operations));
      page.links.forEach((link: Link, position: number) => {
        put(links[position], this.linkObject(link, destination));
      });
    });

    put(
      outline,
      items.length === 0
        ? "<< /Type /Outlines /Count 0 >>"
        : `<< /Type /Outlines /First ${reference(items[0])} /Last ${reference(
            items[items.length - 1],
          )} /Count ${items.length} >>`,
    );
    this.bookmarks.forEach(({ title, target }: Bookmark, index: number) => {
      const previous: string =
        index > 0 ? ` /Prev ${reference(items[index - 1])}` : "";
      const following: string =
        index + 1 < items.length ? ` /Next ${reference(items[index + 1])}` : "";
      put(
        items[index],
        `<< /Title (${literal(title)}) /Parent ${reference(
          outline,
        )}${previous}${following} /Dest ${destination(target)} >>`,
      );
    });
    return serialize(bodies, next);
  }

  private linkObject(
    { area: [x, y, width, height], target }: Link,
    destination: (target: Target) => string,
  ): string {
    return `<< /Type /Annot /Subtype /Link /Rect [${format(x)} ${format(
      this.height - y - height,
    )} ${format(x + width)} ${format(
      this.height - y,
    )}] /Border [0 0 0] /Dest ${destination(target)} >>`;
  }
}

/** A page's drawing operations as a compressed content stream. */
function stream(operations: readonly string[]): Buffer {
  const content: Buffer = deflateSync(latin1(operations.join("\n")));
  return Buffer.concat([
    latin1(`<< /Length ${content.length} /Filter /FlateDecode >>\nstream\n`),
    content,
    latin1("\nendstream"),
  ]);
}

/** The objects one after another, then the table of where each starts. */
function serialize(bodies: ReadonlyMap<number, Buffer>, count: number): Buffer {
  const header: Buffer = latin1("%PDF-1.4\n%\xe2\xe3\xcf\xd3\n");
  const chunks: Buffer[] = [header];
  const offsets: number[] = [];
  let offset: number = header.length;
  for (let object = 1; object < count; object++) {
    const body: Buffer | undefined = bodies.get(object);
    if (!body) {
      throw new Error(`PDF object ${object} has no body`);
    }
    const chunk: Buffer = Buffer.concat([
      latin1(`${object} 0 obj\n`),
      body,
      latin1("\nendobj\n"),
    ]);
    offsets.push(offset);
    chunks.push(chunk);
    offset += chunk.length;
  }
  const xref: string = [
    "xref",
    `0 ${count}`,
    "0000000000 65535 f ",
    ...offsets.map(
      (position: number) => `${String(position).padStart(10, "0")} 00000 n `,
    ),
  ].join("\n");
  chunks.push(
    latin1(
      `${xref}\ntrailer\n<< /Size ${count} /Root 1 0 R /Info 3 0 R >>\nstartxref\n${offset}\n%%EOF\n`,
    ),
  );
  return Buffer.concat(chunks);
}
