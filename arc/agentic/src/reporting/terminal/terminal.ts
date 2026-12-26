import { inspect, stripVTControlCharacters, styleText } from "node:util";
import stringWidth from "string-width";
import type { AgentUsage } from "../../conductor/conductor.ts";
import type { SearchUsage } from "../../data/search.ts";
import type { ReadonlyGrid } from "../../domain/matrix.ts";
import type { ArcPair } from "../../domain/model.ts";
import { block } from "./box.ts";
import { columnsOf, matrixLines } from "./grid.ts";
import { Numbering, type MilestoneKey } from "./numbering.ts";
import { panels, type Panel } from "./panels.ts";
import { colors, frame, pad, width, wrap, type Style } from "./style.ts";
import { table, type TableRow } from "./table.ts";
import { codeLines } from "./value.ts";
import { wordmarks } from "./wordmark.ts";

function sideBySide(columns: readonly string[][]): string[] {
  const widths: number[] = columns.map((lines) =>
    Math.max(...lines.map((line: string) => stringWidth(line))),
  );
  const height: number = Math.max(...columns.map((lines) => lines.length));
  return Array.from({ length: height }, (_, row: number) =>
    columns
      .map((lines, index: number) => pad(lines[row] ?? "", widths[index]))
      .join("  "),
  );
}

function previewMatrix(
  title: string,
  matrix: ReadonlyGrid,
  colored: boolean,
): string[] {
  return [
    styleText("gray", title),
    ...matrixLines(matrix, 0, columnsOf(matrix), colored),
  ];
}

function differenceLines(difference: number, columns: number): string[] {
  const digits: string[] =
    String(difference)
      .padStart(2, "0")
      .replace(/\d/g, (digit: string) => `${digit}\ufe0f\u20e3`)
      .match(/\d\ufe0f\u20e3|./gu) ?? [];
  const prefix = "Difference  ";
  const digitWidth: number = process.platform === "win32" ? 3 : 2;
  if (prefix.length + digits.length * digitWidth <= columns) {
    return [prefix + digits.join("")];
  }
  const perLine: number = Math.max(1, Math.floor(columns / digitWidth));
  return [
    prefix.trimEnd(),
    ...Array.from(
      { length: Math.ceil(digits.length / perLine) },
      (_, index: number) =>
        digits.slice(index * perLine, (index + 1) * perLine).join(""),
    ),
  ];
}

/**
 * Draws a run on the terminal: framed boxes, numbered milestone titles, and
 * one-line steps and alerts between them.
 */
export class Terminal {
  private readonly numbering = new Numbering();

  header({
    version,
    puzzle_id,
    agent,
  }: {
    version: string;
    puzzle_id: string;
    /** Who manages the flow: the conductor, its agent and the agent's model. */
    agent: string;
  }): void {
    this.numbering.begin(0);
    const available: number = width() - 4;
    const horizontal: boolean = available >= 32;
    const limit: number = Math.min(12, available);
    const wordmark: readonly string[] = wordmarks.find((art) =>
      art.every((line: string) => stringWidth(line) <= limit),
    ) ?? ["nuc"];
    const logo: string[] = wordmark.map((line: string) =>
      styleText("greenBright", line),
    );
    const logoWidth: number = Math.max(
      ...logo.map((line: string) => stringWidth(line)),
    );
    const textWidth: number = horizontal
      ? available - logoWidth - 3
      : available;
    const text: string[] = [
      ...wrap(
        "Nucleoid - Logic Language for World Models 🌱🐋🌍",
        textWidth,
      ).map((line: string) => styleText(["bold", "white"], line)),
      ...wrap("Inspired by Nature", textWidth).map((line: string) =>
        styleText("gray", line),
      ),
      "",
      ...wrap("Generalize / Instantiate / Apply", textWidth),
      ...wrap(`Version ${version}`, textWidth).map((line: string) =>
        styleText("gray", line),
      ),
      ...wrap(`Run time (UTC) ${new Date().toISOString()}`, textWidth).map(
        (line: string) => styleText("gray", line),
      ),
      ...wrap(`Puzzle ${puzzle_id}`, textWidth).map((line: string) =>
        styleText("gray", line),
      ),
      ...wrap(`Agent ${agent}`, textWidth).map((line: string) =>
        styleText("gray", line),
      ),
    ];
    const height: number = Math.max(logo.length, text.length);
    const lines: string[] = horizontal
      ? Array.from(
          { length: height },
          (_, index: number) =>
            pad(logo[index] ?? "", logoWidth) + "   " + (text[index] ?? ""),
        )
      : [...logo, "", ...text];
    const contentWidth: number = Math.max(
      ...lines.map((line: string) => stringWidth(line)),
    );
    const inset: string = " ".repeat(
      Math.max(0, Math.floor((available - contentWidth) * 0.5)),
    );
    block("", ["", "", ...lines.map((line: string) => inset + line), "", ""]);
    console.log("");
  }

  /** Opens a stage and restarts the numbering of its milestones. */
  section(index: number, title: string, detail: string): void {
    this.numbering.begin(index);
    const [label, ...continuation] = wrap(
      `${String(index).padStart(2, "0")}  ${title.toUpperCase()}`,
      width() - 4,
    );
    const rule: string = "─".repeat(
      Math.max(0, width() - stringWidth(label) - 3),
    );
    console.log(
      `\n  ${frame("◆")} ${styleText(["bold", "white"], label)} ${frame(rule)}`,
    );
    for (const line of continuation) {
      console.log(`    ${styleText(["bold", "white"], line)}`);
    }
    for (const line of wrap(detail, width() - 2)) {
      console.log(`    ${styleText("gray", line)}`);
    }
    console.log("");
  }

  step(message: string, milestone?: MilestoneKey): void {
    this.bullet(frame("›"), "white", message, milestone);
  }

  rejection(message: string, milestone?: MilestoneKey): void {
    this.bullet(styleText(["bold", "red"], "✗"), "red", message, milestone);
  }

  code(
    title: string,
    source: string | readonly string[],
    milestone?: MilestoneKey,
  ): void {
    block(this.numbering.title(title, milestone), codeLines(source));
  }

  table(
    title: string,
    columns: readonly string[],
    rows: readonly TableRow[],
    milestone?: MilestoneKey,
  ): void {
    table(this.numbering.title(title, milestone), columns, rows);
  }

  grid(title: string, matrix: ReadonlyGrid, milestone?: MilestoneKey): void {
    const heading: string = this.numbering.title(title, milestone);
    const rows: number = matrix.length;
    const columns: number = columnsOf(matrix);
    if (rows === 0 || columns === 0) {
      block(heading, [styleText("gray", "(empty)")]);
      return;
    }

    const rowWidth: number = String(rows - 1).length;
    const chunk: number = Math.max(1, Math.floor((width() - rowWidth - 6) / 3));
    const colored: boolean = colors();
    for (let start = 0; start < columns; start += chunk) {
      const end: number = Math.min(columns, start + chunk);
      block(heading, [
        ...(columns > chunk
          ? [styleText("gray", `Columns ${start}–${end - 1}`), ""]
          : []),
        ...matrixLines(matrix, start, end, colored),
      ]);
    }
  }

  /** A panel takes its number when it is made, so make panels in display order. */
  gridPanel(
    title: string,
    matrix: ReadonlyGrid,
    milestone?: MilestoneKey,
  ): Panel {
    return {
      kind: "grid",
      title: this.numbering.title(title, milestone),
      matrix,
    };
  }

  codePanel(
    title: string,
    source: string | readonly string[],
    milestone?: MilestoneKey,
  ): Panel {
    return {
      kind: "text",
      title: this.numbering.title(title, milestone),
      lines: codeLines(source),
    };
  }

  valuePanel(title: string, data: unknown, milestone?: MilestoneKey): Panel {
    return {
      kind: "value",
      title: this.numbering.title(title, milestone),
      data,
    };
  }

  panels(title: string, groups: readonly Panel[][]): void {
    panels(title, groups);
  }

  /** The training pairs side by side, as many per row as fit, and the test input. */
  puzzle({
    train,
    testInput,
  }: {
    train: readonly ArcPair[];
    testInput: ReadonlyGrid;
  }): void {
    const available: number = width() - 4;
    const colored: boolean = colors();
    let pairs: string[][] = [];
    let used = 0;
    const renderRow = (): void => {
      if (pairs.length === 0) {
        return;
      }
      block("Training", sideBySide(pairs));
      pairs = [];
      used = 0;
    };

    if (train.length === 0) {
      block("Training", [styleText("gray", "(empty)")]);
    }
    for (const [index, { input, output }] of train.entries()) {
      const lines: string[] = [
        styleText(["bold", "white"], `Train ${index + 1}`),
        ...sideBySide([
          previewMatrix("Input", input, colored),
          previewMatrix("Output", output, colored),
        ]),
      ];
      const pairWidth: number = Math.max(
        ...lines.map((line: string) => stringWidth(line)),
      );
      if (pairWidth > available) {
        renderRow();
        this.panels(`Train ${index + 1}`, [
          [this.gridPanel("Input", input), this.gridPanel("Output", output)],
        ]);
        continue;
      }
      if (pairs.length > 0 && used + 2 + pairWidth > available) {
        renderRow();
      }
      used += (pairs.length > 0 ? 2 : 0) + pairWidth;
      pairs.push(lines);
    }
    renderRow();
    this.grid("Test input", testInput);
  }

  usage({ input, output, reasoning, cache_read }: AgentUsage): void {
    const cached: string = cache_read > 0 ? ` (${cache_read} cached)` : "";
    const thought: string = reasoning > 0 ? ` / ${reasoning} reasoning` : "";
    this.note(
      `Model usage  ${input} input${cached} / ${output} output${thought} tokens`,
    );
  }

  searchUsage({ requests, input, cost }: SearchUsage): void {
    this.note(
      [
        `Decision model usage  ${input ?? "unknown"} input tokens`,
        `${requests} ${requests === 1 ? "request" : "requests"}`,
        ...(cost === undefined ? [] : [`$${cost.toFixed(4)}`]),
      ].join(" · "),
    );
  }

  /** A line beside the milestones: it takes no number and joins no group. */
  note(message: string): void {
    const text: string = stripVTControlCharacters(message);
    for (const line of wrap(`↳ ${text}`, width() - 2)) {
      console.log(`    ${styleText("gray", line)}`);
    }
  }

  item(number: number, lines: readonly string[]): void {
    const label = `${String(number).padStart(2)}  `;
    const columns: number = width() - 4 - label.length;
    lines
      .flatMap((line: string) =>
        wrap(stripVTControlCharacters(line), columns).map((part, index) =>
          index === 0 ? part : part.trimStart(),
        ),
      )
      .forEach((line: string, index: number) => {
        const margin: string = index === 0 ? label : " ".repeat(label.length);
        console.log(`      ${styleText("gray", margin + line)}`);
      });
  }

  alert(message: string): void {
    for (const line of wrap(`⚠ ${message}`, width() - 2)) {
      console.warn(`    ${styleText(["bold", "yellow"], line)}`);
    }
  }

  summary(
    difference: number,
    duration: number,
    facts: readonly string[],
  ): void {
    const seconds: number = duration / 1000;
    const elapsed: string =
      seconds < 60
        ? `${seconds.toFixed(1)}s`
        : `${Math.floor(seconds / 60)}m ${(seconds % 60).toFixed(1)}s`;
    const status: string =
      difference === 0
        ? styleText(["bold", "green"], "✓ EXACT MATCH")
        : styleText(["bold", "red"], "◇ MISMATCH");
    block(this.numbering.title("Run complete"), [
      status,
      "",
      ...differenceLines(difference, width() - 4),
      `Elapsed     ⏱️ ${elapsed}`,
      ...facts,
    ]);
    console.log("");
  }

  failure(error: unknown): void {
    const text: string = inspect(error, {
      colors: false,
      depth: null,
      maxArrayLength: null,
      maxStringLength: null,
    });
    block(
      this.numbering.title("Run failed"),
      stripVTControlCharacters(text)
        .split("\n")
        .map((line: string) => styleText("red", line)),
      console.error,
    );
  }

  private bullet(
    marker: string,
    style: Style,
    message: string,
    milestone?: MilestoneKey,
  ): void {
    const [first, ...continuation] = wrap(
      this.numbering.title(
        stripVTControlCharacters(String(message)),
        milestone,
      ),
      width() - 2,
    );
    console.log(`  ${marker} ${styleText(style, first)}`);
    for (const line of continuation) {
      console.log(`    ${styleText(style, line)}`);
    }
  }
}
