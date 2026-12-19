import type { Rgb } from "../domain/palette.ts";
import type { TextStyle } from "./pdf/metrics.ts";

/** The page, in points: US Letter with its margins, header and footer. */
export const page = {
  width: 612,
  height: 792,
  margin: 40,
  top: 52,
  bottom: 792 - 48,
  headerBaseline: 30,
  headerRule: 36,
  footerBaseline: 792 - 26,
} as const;

/** The band between the margins that every box spans. */
export const content = {
  left: page.margin,
  width: page.width - 2 * page.margin,
  right: page.width - page.margin,
} as const;

/** The measures of a box and of the rows inside it. */
export const box = {
  padding: 8,
  titleHeight: 16,
  titleBaseline: 11,
  gap: 10,
  panelGap: 8,
  labelHeight: 10,
} as const;

/** How source code is set: the class declaration and the declarations. */
export const code = {
  leading: 9,
  padding: 5,
  /** The lines one row holds, so a long listing can break across pages. */
  chunk: 60,
  hanging: 8,
  wrapColumnsMinimum: 16,
  gutterWidth: 16,
  valueHeight: 20,
} as const;

/** How one instance is set: its thumbnails beside its implementation. */
export const instance = {
  leading: 8.6,
  hanging: 4,
  padding: 6,
  arrow: 14,
  extent: 44,
  cellMinimum: 1.5,
  cellMaximum: 8,
} as const;

/** When a pair's instances fit beside its grids rather than under them. */
export const beside = {
  share: 0.45,
  columns: 56,
  heightMaximum: 400,
} as const;

/** How a pair's input and output grids are set. */
export const grid = {
  arrow: 22,
  cellMinimum: 2,
  cellMaximum: 14,
  /** The smallest cell that still shows its color number. */
  digitCellMinimum: 9,
  heightMaximum: 220,
} as const;

export const swatch = { size: 14, gap: 6 } as const;

/** The table of contents: its row height and where each column sits. */
export const contents = {
  row: 13,
  columns: {
    dataset: page.margin + 6,
    canvas: page.margin + 210,
    pairs: page.margin + 330,
    instances: page.margin + 410,
    page: content.right - 6,
  },
} as const;

export const colors = {
  ink: [33, 37, 41],
  muted: [108, 117, 125],
  rule: [206, 212, 218],
  titleFill: [241, 243, 245],
  codeFill: [250, 251, 252],
  stripeFill: [248, 249, 250],
  gridLine: [85, 85, 85],
  black: [0, 0, 0],
  white: [255, 255, 255],
} as const satisfies Record<string, Rgb>;

export const styles = {
  title: { font: "sans_bold", size: 20, color: colors.ink },
  heading: { font: "sans_bold", size: 16, color: colors.ink },
  body: { font: "sans", size: 8.5, color: colors.ink },
  total: { font: "sans_bold", size: 8.5, color: colors.ink },
  summary: { font: "sans", size: 8.5, color: colors.muted },
  box: { font: "sans_bold", size: 7.5, color: colors.ink },
  note: { font: "sans", size: 7, color: colors.muted },
  label: { font: "sans", size: 6.5, color: colors.muted },
  code: { font: "mono", size: 7, color: colors.ink },
  gutter: { font: "mono", size: 7, color: colors.muted },
  value: { font: "mono_bold", size: 8, color: colors.ink },
  implementation: { font: "mono", size: 6.8, color: colors.ink },
  name: { font: "mono_bold", size: 6.8, color: colors.ink },
  column: { font: "sans_bold", size: 7.5, color: colors.ink },
  file: { font: "mono", size: 7.5, color: colors.ink },
  count: { font: "sans", size: 7.5, color: colors.ink },
} as const satisfies Record<string, TextStyle>;
