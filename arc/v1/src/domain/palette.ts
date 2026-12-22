export type Rgb = readonly [red: number, green: number, blue: number];

/** The standard colors of ARC color IDs `0` through `9`. */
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

/** Whether dark text reads better than light text on a color. */
export function bright([red, green, blue]: Rgb): boolean {
  return red * 0.299 + green * 0.587 + blue * 0.114 > 160;
}
