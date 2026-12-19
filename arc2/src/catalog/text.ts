import { textWidth, type TextStyle } from "./pdf/metrics.ts";
import { code } from "./theme.ts";

export function plural(count: number, noun: string): string {
  return `${count} ${noun}${count === 1 ? "" : "s"}`;
}

export function clamp(value: number, low: number, high: number): number {
  return Math.min(high, Math.max(low, value));
}

export function sum(values: readonly number[]): number {
  return values.reduce((total: number, value: number) => total + value, 0);
}

/** Breaks prose at spaces so that no line is wider than the width. */
export function wrapText(
  text: string,
  style: TextStyle,
  width: number,
): string[] {
  const lines: string[] = [];
  let line = "";
  for (const word of text.split(" ")) {
    const candidate: string = line === "" ? word : `${line} ${word}`;
    if (line !== "" && textWidth(candidate, style) > width) {
      lines.push(line);
      line = word;
    } else {
      line = candidate;
    }
  }
  return line === "" ? lines : [...lines, line];
}

/**
 * Breaks one line of code to the columns available, at a space where there
 * is one, and indents its continuation lines past the line's own indent.
 */
export function wrapCode(
  line: string,
  available: number,
  hanging: number,
): string[] {
  const columns: number = Math.max(available, code.wrapColumnsMinimum);
  const leading: number = line.length - line.trimStart().length;
  const indent: string = " ".repeat(
    Math.min(Math.floor(columns / 2), leading + hanging),
  );
  const lines: string[] = [];
  let rest: string = line;
  let prefix = "";
  while (prefix.length + rest.length > columns) {
    const room: number = columns - prefix.length;
    const start: number = rest.length - rest.trimStart().length;
    const space: number = rest.lastIndexOf(" ", room);
    const cut: number = space > start ? space : room;
    lines.push(prefix + rest.slice(0, cut).trimEnd());
    rest = rest.slice(cut).trimStart();
    prefix = indent;
  }
  return rest === "" && lines.length > 0 ? lines : [...lines, prefix + rest];
}

/** How many characters of a fixed-width style fit in a width. */
export function codeColumns(width: number, style: TextStyle): number {
  return Math.floor(width / textWidth(" ", style));
}
