const namespace = "http://www.w3.org/2000/svg";

const paths = {
  search: "M11.5 7a4.5 4.5 0 1 1-9 0a4.5 4.5 0 0 1 9 0zM10.4 10.4L14 14",
  study:
    "M2.5 3.5h4a1.5 1.5 0 0 1 1.5 1.5a1.5 1.5 0 0 1 1.5-1.5h4v8.5h-4A1.5 1.5 0 0 0 8 13.5A1.5 1.5 0 0 0 6.5 12h-4zM8 5v8.5",
  learn: "M8 2l1.6 4.4L14 8l-4.4 1.6L8 14l-1.6-4.4L2 8l4.4-1.6z",
  predict:
    "M14 8a6 6 0 1 1-12 0a6 6 0 0 1 12 0zM10.5 8a2.5 2.5 0 1 1-5 0a2.5 2.5 0 0 1 5 0z",
  compare: "M2.5 4h4.5v8H2.5zM9 4h4.5v8H9z",
  check: "M3.5 8.5l3 3l6-7",
  cross: "M4 4l8 8M12 4l-8 8",
  remark: "M3 3.5h10v7H8l-3 2.5v-2.5H3z",
  layers: "M8 2.5l5.5 3L8 8.5l-5.5-3zM2.5 8.5L8 11.5l5.5-3",
  code: "M6 4.5L2.5 8L6 11.5M10 4.5L13.5 8L10 11.5",
  objects: "M2.5 2.5H7V7H2.5zM9 2.5h4.5V7H9zM2.5 9H7v4.5H2.5zM9 9h4.5v4.5H9z",
  play: "M5 3.5l7 4.5l-7 4.5z",
  copy: "M5.5 5.5h7v7h-7zM3.5 10.5v-7h7",
  draw: "M3 13l.6-2.8L10.8 3a1.2 1.2 0 0 1 1.7 0l.5.5a1.2 1.2 0 0 1 0 1.7L5.8 12.4z",
  flag: "M4 14V2.5M4 3h8l-2 2.75L12 8.5H4",
  alert: "M8 2.5l6 10.5H2zM8 6.5v3M8 11.3v.2",
  again: "M13 8a5 5 0 1 1-1.5-3.5M13 3v2.5h-2.5",
  list: "M5.5 4h8M5.5 8h8M5.5 12h8M2.5 4h.2M2.5 8h.2M2.5 12h.2",
  info: "M14 8a6 6 0 1 1-12 0a6 6 0 0 1 12 0zM8 7.2v3.6M8 5.1v.2",
  grammar:
    "M6 2.5c-1.5 0-2 .7-2 2v1.7c0 .9-.5 1.5-1.5 1.8c1 .3 1.5.9 1.5 1.8v1.7c0 1.3.5 2 2 2M10 2.5c1.5 0 2 .7 2 2v1.7c0 .9.5 1.5 1.5 1.8c-1 .3-1.5.9-1.5 1.8v1.7c0 1.3-.5 2-2 2",
  stop: "M4 4h8v8H4z",
  follow: "M8 3v9M4.5 8.5L8 12l3.5-3.5",
} as const;

export type IconName = keyof typeof paths;

export function icon(name: IconName): SVGSVGElement {
  const svg: SVGSVGElement = document.createElementNS(namespace, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("class", "icon");
  svg.setAttribute("aria-hidden", "true");
  const path: SVGElement = document.createElementNS(namespace, "path");
  path.setAttribute("d", paths[name]);
  svg.append(path);
  return svg;
}
