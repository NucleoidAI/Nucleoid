import { styleText } from "node:util";
import stringWidth from "string-width";
import wrapAnsi from "wrap-ansi";

export type Style = Parameters<typeof styleText>[0];

/** Prints one line; `console.log`, or `console.error` for failures. */
export type Write = (line: string) => void;

/** The columns a box may span: the window's, up to 120. */
export function width(): number {
  return Math.max(8, Math.min(120, (process.stdout.columns ?? 124) - 4));
}

/** Whether styled text carries colors, which follows the terminal. */
export function colors(): boolean {
  return styleText("red", ".") !== ".";
}

export function frame(text: string): string {
  return styleText("gray", text);
}

export function expand(text: string): string {
  return String(text).replace(/\t/g, "    ");
}

export function wrap(text: string, columns: number): string[] {
  return wrapAnsi(expand(text), Math.max(1, columns), {
    hard: true,
    trim: false,
  }).split("\n");
}

export function pad(text: string, columns: number): string {
  return text + " ".repeat(Math.max(0, columns - stringWidth(text)));
}
