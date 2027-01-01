import { Ansi, plain, type Color, type Run, type Style } from "./ansi.ts";
import { cellsOf, isPrintable } from "./cells.ts";
import { paletteIndex } from "./palette.ts";

interface Look {
  className: string;
  color: string | undefined;
  background: string | undefined;
}

type Ground = "f" | "b";

const columns = 124;
const groupSize = 64;
const scrollback = 30000;
const frameBudget = 10;
const unseenBudget = 200;
const patience = 250;
const budgetCheck = 64;
const smallestCell = 4;
const largestCell = 8.5;
const leading = 1.25;
const probeSize = 100;
const probeRepeats = 8;
const tolerance = 0.05;
const nearEnd = 2;
const away = 0.5;
const upward: ReadonlySet<string> = new Set(["ArrowUp", "PageUp", "Home"]);

function lookOf(style: Style): Look {
  const classes: string[] = [];
  const look: Look = { className: "", color: undefined, background: undefined };
  const paint = (color: Color, ground: Ground): void => {
    if (color === undefined) {
      return;
    }
    if (ground === "b") {
      classes.push("bg");
    }
    if (typeof color === "number") {
      classes.push(`${ground}${color}`);
      return;
    }
    const known: number | undefined = paletteIndex.get(color);
    if (ground === "b" && known !== undefined) {
      classes.push(`a${known}`);
    } else if (ground === "b") {
      look.background = `rgb(${color})`;
    } else {
      look.color = `rgb(${color})`;
    }
  };
  if (style.inverse) {
    classes.push("bg", "inverse");
    paint(style.background, "f");
    paint(style.foreground, "b");
  } else {
    paint(style.foreground, "f");
    paint(style.background, "b");
  }
  const marks: readonly (readonly [boolean, string])[] = [
    [style.bold, "bold"],
    [style.dim, "dim"],
    [style.italic, "italic"],
    [style.underline, "underline"],
    [style.strike, "strike"],
  ];
  for (const [on, name] of marks) {
    if (on) {
      classes.push(name);
    }
  }
  look.className = [...new Set(classes)].join(" ");
  return look;
}

export class TerminalView {
  onFollow: (following: boolean) => void = () => undefined;

  private readonly root: HTMLElement;
  private readonly body: HTMLElement;
  private readonly probe: HTMLElement;
  private readonly parser = new Ansi();
  private readonly looks = new Map<Style, Look>();
  private readonly fitting = new Map<string, boolean>();
  private queue: string[] = [];
  private pending: Run[][] = [];
  private group: HTMLElement | undefined;
  private count = 0;
  private closing = false;
  private scheduled = false;
  private frame = 0;
  private timer = 0;
  private following = true;
  private unit = 0;
  private lineHeight = 0;
  private pinned = 0;

  constructor(root: HTMLElement) {
    this.root = root;
    this.body = document.createElement("div");
    this.body.className = "term-lines";
    this.probe = document.createElement("span");
    this.probe.className = "term-probe";
    this.probe.setAttribute("aria-hidden", "true");
    root.append(this.probe, this.body);
    root.addEventListener(
      "scroll",
      () => {
        this.track();
      },
      { passive: true },
    );
    root.addEventListener(
      "wheel",
      (event: WheelEvent) => {
        if (event.deltaY < 0) {
          this.follow(false);
        }
      },
      { passive: true },
    );
    root.addEventListener("keydown", (event: KeyboardEvent) => {
      if (upward.has(event.key)) {
        this.follow(false);
      }
    });
    root.addEventListener("pointerdown", (event: PointerEvent) => {
      if (event.target === root) {
        this.follow(false);
      }
    });
    new ResizeObserver(() => {
      this.fit();
    }).observe(root);
    this.fit();
  }

  reset(): void {
    this.parser.reset();
    this.queue = [];
    this.pending = [];
    this.closing = false;
    this.body.replaceChildren();
    this.group = undefined;
    this.count = 0;
    this.pinned = 0;
    this.follow(true);
  }

  write(text: string): void {
    this.queue.push(text);
    this.schedule();
  }

  end(): void {
    this.closing = true;
    this.schedule();
  }

  latest(): void {
    this.follow(true);
    this.pin();
  }

  fit(): void {
    if (this.root.clientWidth === 0) {
      return;
    }
    if (this.unit === 0) {
      this.unit = this.advance("0");
    }
    if (this.unit === 0) {
      return;
    }
    const style: CSSStyleDeclaration = getComputedStyle(this.root);
    const inner: number =
      this.root.clientWidth -
      parseFloat(style.paddingLeft) -
      parseFloat(style.paddingRight);
    const ratio: number = window.devicePixelRatio || 1;
    const cell: number =
      Math.min(
        Math.floor(largestCell * ratio),
        Math.max(
          Math.ceil(smallestCell * ratio),
          Math.floor((inner * ratio) / columns),
        ),
      ) / ratio;
    const font: number = (cell * probeSize) / this.unit;
    const line: number = Math.round(font * leading * ratio) / ratio;
    const top: number =
      this.lineHeight > 0 ? this.root.scrollTop / this.lineHeight : 0;
    this.root.style.setProperty("--term-cell", `${cell}px`);
    this.root.style.setProperty("--term-font", `${font}px`);
    this.root.style.setProperty("--term-line", `${line}px`);
    this.lineHeight = line;
    if (this.following) {
      this.pin();
    } else {
      this.root.scrollTop = top * line;
    }
  }

  private pin(): void {
    this.root.scrollTop = this.root.scrollHeight;
    this.pinned = this.root.scrollTop;
  }

  private follow(following: boolean): void {
    if (following !== this.following) {
      this.following = following;
      this.onFollow(following);
    }
  }

  private track(): void {
    const { scrollHeight, scrollTop, clientHeight } = this.root;
    if (scrollHeight - scrollTop - clientHeight < this.lineHeight * nearEnd) {
      this.follow(true);
    } else if (scrollTop < this.pinned - this.lineHeight * away) {
      this.follow(false);
    }
  }

  private schedule(): void {
    if (this.scheduled) {
      return;
    }
    this.scheduled = true;
    const drain = (): void => {
      this.drain();
    };
    this.frame = requestAnimationFrame(drain);
    this.timer = window.setTimeout(drain, patience);
  }

  private drain(): void {
    cancelAnimationFrame(this.frame);
    window.clearTimeout(this.timer);
    this.scheduled = false;
    const started: number = performance.now();
    const budget: number = document.hidden ? unseenBudget : frameBudget;
    for (const text of this.queue) {
      this.pending.push(...this.parser.feed(text));
    }
    this.queue = [];
    if (this.closing) {
      this.pending.push(...this.parser.end());
      this.closing = false;
    }

    let done = 0;
    while (done < this.pending.length) {
      this.append(this.pending[done]);
      done += 1;
      if (done % budgetCheck === 0 && performance.now() - started > budget) {
        break;
      }
    }
    this.pending.splice(0, done);
    this.trim();
    if (this.following) {
      this.pin();
    }
    if (this.pending.length > 0) {
      this.schedule();
    }
  }

  private append(runs: readonly Run[]): void {
    if (!this.group || this.group.childElementCount >= groupSize) {
      this.seal();
      this.group = document.createElement("div");
      this.group.className = "group";
      this.body.append(this.group);
    }
    this.group.append(this.row(runs));
    this.count += 1;
  }

  private seal(): void {
    if (!this.group) {
      return;
    }
    if (this.lineHeight > 0) {
      const rows: number = Math.round(
        this.group.getBoundingClientRect().height / this.lineHeight,
      );
      this.group.style.setProperty("--rows", String(rows));
    }
    this.group.classList.add("full");
  }

  private trim(): void {
    let removed = 0;
    while (this.count > scrollback) {
      const oldest: Element | null = this.body.firstElementChild;
      if (!oldest || oldest === this.group) {
        break;
      }
      removed += oldest.getBoundingClientRect().height;
      this.count -= oldest.childElementCount;
      oldest.remove();
    }
    if (removed > 0 && !this.following) {
      this.root.scrollTop -= removed;
    }
  }

  private row(runs: readonly Run[]): HTMLElement {
    const row: HTMLElement = document.createElement("div");
    row.className = "ln";
    for (const { text, style } of runs) {
      if (style === plain) {
        row.append(...this.glyphs(text));
        continue;
      }
      const span: HTMLElement = document.createElement("span");
      const look: Look = this.look(style);
      span.className = look.className;
      if (look.color !== undefined) {
        span.style.color = look.color;
      }
      if (look.background !== undefined) {
        span.style.backgroundColor = look.background;
      }
      span.append(...this.glyphs(text));
      row.append(span);
    }
    return row;
  }

  private look(style: Style): Look {
    let look: Look | undefined = this.looks.get(style);
    if (!look) {
      look = lookOf(style);
      this.looks.set(style, look);
    }
    return look;
  }

  private glyphs(text: string): (string | HTMLElement)[] {
    if (isPrintable(text)) {
      return [text];
    }
    const nodes: (string | HTMLElement)[] = [];
    let fitted = "";
    for (const cell of cellsOf(text)) {
      if (cell.width === 1 && this.fits(cell.text)) {
        fitted += cell.text;
        continue;
      }
      if (fitted !== "") {
        nodes.push(fitted);
        fitted = "";
      }
      const box: HTMLElement = document.createElement("span");
      box.className = cell.width === 2 ? "w2" : "w1";
      box.textContent = cell.text;
      nodes.push(box);
    }
    if (fitted !== "") {
      nodes.push(fitted);
    }
    return nodes;
  }

  private fits(glyph: string): boolean {
    let fits: boolean | undefined = this.fitting.get(glyph);
    if (fits === undefined) {
      fits =
        this.unit > 0 && Math.abs(this.advance(glyph) - this.unit) < tolerance;
      this.fitting.set(glyph, fits);
    }
    return fits;
  }

  private advance(glyph: string): number {
    this.probe.textContent = glyph.repeat(probeRepeats);
    return this.probe.getBoundingClientRect().width / probeRepeats;
  }
}
