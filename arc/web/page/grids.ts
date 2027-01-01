import type { Grid } from "../src/model.ts";

export interface Size {
  rows: number;
  columns: number;
}

const namespace = "http://www.w3.org/2000/svg";
const background = 0;

export function sizeOf(grid: Grid): Size {
  return {
    rows: grid.length,
    columns: Math.max(0, ...grid.map((row: number[]) => row.length)),
  };
}

export function sizeText(grid: Grid): string {
  const { rows, columns } = sizeOf(grid);
  return `${columns}×${rows}`;
}

function shape(name: string, attributes: Record<string, string>): SVGElement {
  const element: SVGElement = document.createElementNS(namespace, name);
  for (const [key, value] of Object.entries(attributes)) {
    element.setAttribute(key, value);
  }
  return element;
}

function fills(grid: Grid): Map<number, string> {
  const paths = new Map<number, string>();
  for (const [y, row] of grid.entries()) {
    let x = 0;
    while (x < row.length) {
      const value: number = row[x];
      let end: number = x + 1;
      while (end < row.length && row[end] === value) {
        end += 1;
      }
      if (value !== background) {
        const length: number = end - x;
        paths.set(
          value,
          `${paths.get(value) ?? ""}M${x} ${y}h${length}v1h-${length}z`,
        );
      }
      x = end;
    }
  }
  return paths;
}

function rules({ rows, columns }: Size): string {
  const vertical: string[] = Array.from(
    { length: Math.max(0, columns - 1) },
    (_, index: number) => `M${index + 1} 0V${rows}`,
  );
  const horizontal: string[] = Array.from(
    { length: Math.max(0, rows - 1) },
    (_, index: number) => `M0 ${index + 1}H${columns}`,
  );
  return [...vertical, ...horizontal].join("");
}

export function drawGrid(grid: Grid, ruled: boolean): SVGSVGElement {
  const size: Size = sizeOf(grid);
  const svg = document.createElementNS(namespace, "svg");
  svg.setAttribute(
    "viewBox",
    `0 0 ${Math.max(1, size.columns)} ${Math.max(1, size.rows)}`,
  );
  svg.setAttribute("class", "grid");
  svg.setAttribute("role", "img");
  svg.setAttribute("aria-label", `Grid of ${sizeText(grid)} cells`);
  svg.append(
    shape("rect", {
      width: String(size.columns),
      height: String(size.rows),
      class: `c${background}`,
    }),
  );
  for (const [value, d] of fills(grid)) {
    svg.append(shape("path", { d, class: `c${value}` }));
  }
  if (ruled) {
    svg.append(shape("path", { d: rules(size), class: "grid-rules" }));
  }
  return svg;
}
