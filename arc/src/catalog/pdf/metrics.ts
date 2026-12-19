import type { Rgb } from "../../domain/palette.ts";

/** The fonts a document may use, in the order of their `/F` resources. */
export const FONTS = ["sans", "sans_bold", "mono", "mono_bold"] as const;

export type Font = (typeof FONTS)[number];

/** How a run of text is set: its font, its size in points and its color. */
export interface TextStyle {
  readonly font: Font;
  readonly size: number;
  readonly color: Rgb;
}

export const BASE_FONTS: Readonly<Record<Font, string>> = {
  sans: "Helvetica",
  sans_bold: "Helvetica-Bold",
  mono: "Courier",
  mono_bold: "Courier-Bold",
};

// Advance widths of ASCII 32 to 126 in thousandths of the font size, from the
// Adobe metrics of the standard Helvetica fonts; Courier advances 600.
const SANS_WIDTHS: readonly number[] = [
  278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278,
  278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584,
  584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556,
  833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278,
  278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222,
  500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500,
  500, 334, 260, 334, 584,
];

const SANS_BOLD_WIDTHS: readonly number[] = [
  278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278,
  278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584,
  584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611,
  833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333,
  278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278,
  556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556,
  500, 389, 280, 389, 584,
];

const MONO_WIDTH = 600;

/** The characters beyond ASCII a document may show, as WinAnsi codes. */
const WIN_ANSI: ReadonlyMap<string, number> = new Map([
  ["•", 0x95],
  ["–", 0x96],
  ["—", 0x97],
  ["·", 0xb7],
  ["×", 0xd7],
]);

const WIN_ANSI_WIDTHS: ReadonlyMap<number, number> = new Map([
  [0x95, 350],
  [0x96, 556],
  [0x97, 1000],
  [0xb7, 278],
  [0xd7, 584],
]);

/** `?`, which stands in for a character the encoding does not have. */
const UNKNOWN_CODE = 0x3f;

function codes(text: string): number[] {
  return Array.from(text, (character: string) => {
    const code: number = character.codePointAt(0) ?? UNKNOWN_CODE;
    return code >= 32 && code <= 126
      ? code
      : (WIN_ANSI.get(character) ?? UNKNOWN_CODE);
  });
}

function advance(code: number, font: Font): number {
  if (font === "mono" || font === "mono_bold") {
    return MONO_WIDTH;
  }
  const widths = font === "sans_bold" ? SANS_BOLD_WIDTHS : SANS_WIDTHS;
  return widths[code - 32] ?? WIN_ANSI_WIDTHS.get(code) ?? MONO_WIDTH;
}

/** The width of a run of text in points. */
export function textWidth(
  text: string,
  { font, size }: Pick<TextStyle, "font" | "size">,
): number {
  const units: number = codes(text).reduce(
    (total: number, code: number) => total + advance(code, font),
    0,
  );
  return (units * size) / 1000;
}

/** The text as the body of a PDF literal string, without its parentheses. */
export function literal(text: string): string {
  return codes(text)
    .map((code: number) => {
      if (code === 0x28 || code === 0x29 || code === 0x5c) {
        return `\\${String.fromCharCode(code)}`;
      }
      return code > 126
        ? `\\${code.toString(8).padStart(3, "0")}`
        : String.fromCharCode(code);
    })
    .join("");
}
