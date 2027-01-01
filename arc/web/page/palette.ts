export type Rgb = readonly [number, number, number];

export const palette: readonly Rgb[] = [
  [0, 0, 0],
  [0, 116, 217],
  [255, 65, 54],
  [46, 204, 64],
  [255, 220, 0],
  [170, 170, 170],
  [240, 18, 190],
  [255, 133, 27],
  [127, 219, 255],
  [135, 12, 37],
];

export const paletteIndex: ReadonlyMap<string, number> = new Map(
  palette.map((color: Rgb, index: number) => [color.join(","), index]),
);

export function definePalette(root: HTMLElement): void {
  for (const [index, color] of palette.entries()) {
    root.style.setProperty(`--arc-${index}`, `rgb(${color.join(" ")})`);
  }
}
