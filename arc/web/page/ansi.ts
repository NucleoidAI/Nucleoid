import { widthOf } from "./cells.ts";

export type Color = number | string | undefined;

export interface Style {
  readonly foreground: Color;
  readonly background: Color;
  readonly bold: boolean;
  readonly dim: boolean;
  readonly italic: boolean;
  readonly underline: boolean;
  readonly inverse: boolean;
  readonly strike: boolean;
}

export interface Run {
  text: string;
  style: Style;
}

export const plain: Style = {
  foreground: undefined,
  background: undefined,
  bold: false,
  dim: false,
  italic: false,
  underline: false,
  inverse: false,
  strike: false,
};

const escape = "\u001b";
const bell = "\u0007";
const tabStop = 8;
const cubeSteps: readonly number[] = [0, 95, 135, 175, 215, 255];

function keyOf(style: Style): string {
  return [
    style.foreground,
    style.background,
    style.bold,
    style.dim,
    style.italic,
    style.underline,
    style.inverse,
    style.strike,
  ].join("|");
}

const styles = new Map<string, Style>([[keyOf(plain), plain]]);

function intern(style: Style): Style {
  const key: string = keyOf(style);
  const known: Style | undefined = styles.get(key);
  if (known) {
    return known;
  }
  styles.set(key, style);
  return style;
}

function indexed(index: number): Color {
  if (index < 16) {
    return index;
  }
  if (index < 232) {
    const cube: number = index - 16;
    return [
      cubeSteps[Math.floor(cube / 36)],
      cubeSteps[Math.floor(cube / 6) % 6],
      cubeSteps[cube % 6],
    ].join(",");
  }
  const gray: number = 8 + (index - 232) * 10;
  return [gray, gray, gray].join(",");
}

function extended(codes: readonly number[], at: number): [Color, number] {
  const mode: number | undefined = codes[at + 1];
  if (mode === 5) {
    const index: number = codes[at + 2] ?? 0;
    return [index >= 0 && index < 256 ? indexed(index) : undefined, 2];
  }
  if (mode === 2) {
    const channels: number[] = [2, 3, 4].map((offset: number) =>
      Math.max(0, Math.min(255, codes[at + offset] ?? 0)),
    );
    return [channels.join(","), 4];
  }
  return [undefined, 0];
}

function apply(style: Style, parameters: string): Style {
  const codes: number[] = parameters
    .split(";")
    .map((code: string) => (code === "" ? 0 : Number.parseInt(code, 10)));
  let next: Style = style;
  for (let at = 0; at < codes.length; at += 1) {
    const code: number = codes[at];
    if (code === 0) {
      next = plain;
    } else if (code === 1) {
      next = { ...next, bold: true };
    } else if (code === 2) {
      next = { ...next, dim: true };
    } else if (code === 3) {
      next = { ...next, italic: true };
    } else if (code === 4) {
      next = { ...next, underline: true };
    } else if (code === 7) {
      next = { ...next, inverse: true };
    } else if (code === 9) {
      next = { ...next, strike: true };
    } else if (code === 22) {
      next = { ...next, bold: false, dim: false };
    } else if (code === 23) {
      next = { ...next, italic: false };
    } else if (code === 24) {
      next = { ...next, underline: false };
    } else if (code === 27) {
      next = { ...next, inverse: false };
    } else if (code === 29) {
      next = { ...next, strike: false };
    } else if (code >= 30 && code <= 37) {
      next = { ...next, foreground: code - 30 };
    } else if (code === 38) {
      const [foreground, used] = extended(codes, at);
      next = { ...next, foreground };
      at += used;
    } else if (code === 39) {
      next = { ...next, foreground: undefined };
    } else if (code >= 40 && code <= 47) {
      next = { ...next, background: code - 40 };
    } else if (code === 48) {
      const [background, used] = extended(codes, at);
      next = { ...next, background };
      at += used;
    } else if (code === 49) {
      next = { ...next, background: undefined };
    } else if (code >= 90 && code <= 97) {
      next = { ...next, foreground: code - 90 + 8 };
    } else if (code >= 100 && code <= 107) {
      next = { ...next, background: code - 100 + 8 };
    }
  }
  return intern(next);
}

function within(text: string, at: number, from: number, to: number): boolean {
  const code: number = text.charCodeAt(at);
  return code >= from && code <= to;
}

export class Ansi {
  private style: Style = plain;
  private rest = "";

  reset(): void {
    this.style = plain;
    this.rest = "";
  }

  feed(text: string): Run[][] {
    const lines: string[] = (this.rest + text).split("\n");
    this.rest = lines.pop() ?? "";
    return lines.map((line: string) => this.line(line));
  }

  end(): Run[][] {
    const { rest } = this;
    this.rest = "";
    return rest === "" ? [] : [this.line(rest)];
  }

  private line(source: string): Run[] {
    const line: string = source.endsWith("\r") ? source.slice(0, -1) : source;
    const runs: Run[] = [];
    let text = "";
    const push = (): void => {
      if (text === "") {
        return;
      }
      const last: Run | undefined = runs.at(-1);
      if (last?.style === this.style) {
        last.text += text;
      } else {
        runs.push({ text, style: this.style });
      }
      text = "";
    };

    let at = 0;
    while (at < line.length) {
      const character: string = line[at];
      if (character === escape) {
        at = this.sequence(line, at, push);
      } else if (character === "\r") {
        text = "";
        runs.length = 0;
        at += 1;
      } else if (character === "\t") {
        const column: number =
          runs.reduce((sum: number, run: Run) => sum + widthOf(run.text), 0) +
          widthOf(text);
        text += " ".repeat(tabStop - (column % tabStop));
        at += 1;
      } else {
        if (character >= " " && character !== "\u007f") {
          text += character;
        }
        at += 1;
      }
    }
    push();
    return runs;
  }

  private sequence(line: string, start: number, push: () => void): number {
    const kind: string | undefined = line[start + 1];
    if (kind === "[") {
      let at: number = start + 2;
      while (at < line.length && within(line, at, 0x30, 0x3f)) {
        at += 1;
      }
      const parameters: string = line.slice(start + 2, at);
      while (at < line.length && within(line, at, 0x20, 0x2f)) {
        at += 1;
      }
      if (line[at] === "m") {
        push();
        this.style = apply(this.style, parameters);
      }
      return at + 1;
    }
    if (kind === "]") {
      const ends: number[] = [
        line.indexOf(bell, start + 2),
        line.indexOf(`${escape}\\`, start + 2),
      ].filter((end: number) => end >= 0);
      if (ends.length === 0) {
        return line.length;
      }
      const end: number = Math.min(...ends);
      return end + (line[end] === bell ? 1 : 2);
    }
    return start + 2;
  }
}
