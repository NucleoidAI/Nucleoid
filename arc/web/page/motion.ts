const duration = 650;
const patience = 120;
const thousand = 1000;
const million = 1000000;

export function still(): boolean {
  return document.documentElement.dataset.motion === "off";
}

export function soon(work: () => void): () => void {
  let frame = 0;
  let timer = 0;
  let waiting = false;
  const run = (): void => {
    cancelAnimationFrame(frame);
    window.clearTimeout(timer);
    waiting = false;
    work();
  };
  return (): void => {
    if (waiting) {
      return;
    }
    waiting = true;
    frame = requestAnimationFrame(run);
    timer = window.setTimeout(run, patience);
  };
}

export function whole(value: number): string {
  return Math.round(value).toLocaleString("en-US");
}

export function compact(value: number): string {
  const rounded: number = Math.round(value);
  if (rounded >= million) {
    return `${(rounded / million).toFixed(2)}M`;
  }
  if (rounded >= thousand * 10) {
    return `${(rounded / thousand).toFixed(1)}k`;
  }
  return rounded.toLocaleString("en-US");
}

export function money(value: number): string {
  return `$${value.toFixed(4)}`;
}

export class Counter {
  private readonly node: HTMLElement;
  private readonly format: (value: number) => string;
  private readonly again: () => void;
  private value = 0;
  private from = 0;
  private to = 0;
  private began = 0;

  constructor(node: HTMLElement, format: (value: number) => string) {
    this.node = node;
    this.format = format;
    this.again = soon(() => {
      this.advance();
    });
    this.show(0);
  }

  set(value: number, animated: boolean): void {
    if (value === this.to) {
      return;
    }
    this.from = this.value;
    this.to = value;
    this.began = performance.now();
    if (!animated || still()) {
      this.from = value;
      this.show(value);
      return;
    }
    this.again();
  }

  private advance(): void {
    if (this.from === this.to) {
      return;
    }
    const progress: number = Math.min(
      1,
      (performance.now() - this.began) / duration,
    );
    this.show(this.from + (this.to - this.from) * (1 - (1 - progress) ** 3));
    if (progress < 1) {
      this.again();
    } else {
      this.from = this.to;
    }
  }

  private show(value: number): void {
    this.value = value;
    this.node.textContent = this.format(value);
  }
}
