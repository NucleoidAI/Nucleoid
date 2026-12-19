import { stripVTControlCharacters, styleText } from "node:util";
import { frame, pad, width, wrap, type Write } from "./style.ts";

/** Prints lines in one framed box, under a title row when there is a title. */
export function block(
  title: string,
  lines: readonly string[],
  write: Write = console.log,
): void {
  const columns: number = width() - 4;
  const rule: string = "─".repeat(columns + 2);
  const output = write === console.error ? process.stderr : process.stdout;
  const rightBorder: string = output.isTTY ? `\x1b[${columns + 6}G` : " ";
  const row = (line: string): void => {
    const content: string = output.isTTY ? line : pad(line, columns);
    write(`  ${frame("│")} ${content}${rightBorder}${frame("│")}`);
  };
  write(`\n  ${frame(`┌${rule}┐`)}`);
  if (title !== "") {
    for (const line of wrap(stripVTControlCharacters(String(title)), columns)) {
      row(styleText(["bold", "white"], line));
    }
    write(`  ${frame(`├${rule}┤`)}`);
  }
  for (const line of lines) {
    for (const wrapped of wrap(line, columns)) {
      row(styleText("white", wrapped));
    }
  }
  write(`  ${frame(`└${rule}┘`)}`);
}
