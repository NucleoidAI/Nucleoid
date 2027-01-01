import type { PuzzleSummary } from "../src/model.ts";
import { drawGrid } from "./grids.ts";

const gap = 4;
const largestTile = 84;
const smallestTile = 8;

const steps: Readonly<Record<string, (columns: number) => number>> = {
  ArrowLeft: () => -1,
  ArrowRight: () => 1,
  ArrowUp: (columns: number) => -columns,
  ArrowDown: (columns: number) => columns,
  Home: () => -Infinity,
  End: () => Infinity,
};

export class Mosaic {
  onSelect: (id: string) => void = () => undefined;
  onPoint: (puzzle: PuzzleSummary | undefined) => void = () => undefined;

  private readonly root: HTMLElement;
  private readonly tiles = new Map<string, HTMLButtonElement>();
  private puzzles: PuzzleSummary[] = [];
  private shown: PuzzleSummary[] = [];
  private signature = "";
  private query = "";
  private selected: string | undefined;
  private running: string | undefined;
  private columns = 1;

  constructor(root: HTMLElement) {
    this.root = root;
    root.addEventListener("click", (event: MouseEvent) => {
      const id: string | undefined = this.idOf(event.target);
      if (id !== undefined) {
        this.onSelect(id);
      }
    });
    root.addEventListener("pointerover", (event: PointerEvent) => {
      const id: string | undefined = this.idOf(event.target);
      this.onPoint(this.puzzles.find((puzzle) => puzzle.id === id));
    });
    root.addEventListener("pointerleave", () => {
      this.onPoint(undefined);
    });
    root.addEventListener("keydown", (event: KeyboardEvent) => {
      this.step(event);
    });
    new ResizeObserver(() => {
      this.layout();
    }).observe(root);
  }

  get count(): number {
    return this.shown.length;
  }

  set(puzzles: PuzzleSummary[]): void {
    const signature: string = puzzles
      .map(({ id, pairs, cover }) => `${id}:${pairs}:${cover.join(";")}`)
      .join("|");
    if (signature === this.signature) {
      return;
    }
    this.signature = signature;
    this.puzzles = puzzles;
    this.tiles.clear();
    this.root.replaceChildren(
      ...puzzles.map((puzzle: PuzzleSummary) => {
        const tile: HTMLButtonElement = document.createElement("button");
        tile.type = "button";
        tile.className = "tile";
        tile.dataset.id = puzzle.id;
        tile.setAttribute("role", "option");
        tile.setAttribute("aria-label", `Puzzle ${puzzle.id}`);
        tile.tabIndex = -1;
        tile.append(drawGrid(puzzle.cover, false));
        this.tiles.set(puzzle.id, tile);
        return tile;
      }),
    );
    this.filter(this.query);
    this.select(this.selected);
    this.mark(this.running);
  }

  filter(query: string): void {
    this.query = query.trim().toLowerCase();
    this.shown = this.puzzles.filter(({ id }) => id.includes(this.query));
    for (const { id } of this.puzzles) {
      const tile: HTMLButtonElement | undefined = this.tiles.get(id);
      if (tile) {
        tile.hidden = !id.includes(this.query);
      }
    }
    this.layout();
    this.focusable();
  }

  select(id: string | undefined): void {
    this.selected = id;
    for (const [tileId, tile] of this.tiles) {
      tile.setAttribute("aria-selected", String(tileId === id));
    }
    this.focusable();
  }

  mark(running: string | undefined): void {
    this.running = running;
    for (const [id, tile] of this.tiles) {
      tile.classList.toggle("running", id === running);
    }
  }

  layout(): void {
    const count: number = this.shown.length;
    const { clientWidth: width, clientHeight: height } = this.root;
    if (count === 0 || width === 0 || height === 0) {
      return;
    }
    let size = 0;
    let columns = 1;
    for (let across = 1; across <= count; across += 1) {
      const rows: number = Math.ceil(count / across);
      const fit: number = Math.floor(
        Math.min(
          largestTile,
          (width - gap * (across - 1)) / across,
          (height - gap * (rows - 1)) / rows,
        ),
      );
      if (fit >= size) {
        size = fit;
        columns = across;
      }
    }
    this.columns = columns;
    this.root.style.setProperty("--tile", `${Math.max(smallestTile, size)}px`);
    this.root.style.setProperty("--tile-columns", String(columns));
  }

  private idOf(target: EventTarget | null): string | undefined {
    return target instanceof Element
      ? target.closest<HTMLElement>(".tile")?.dataset.id
      : undefined;
  }

  private focusable(): void {
    const home: string | undefined = this.shown.some(
      ({ id }) => id === this.selected,
    )
      ? this.selected
      : this.shown[0]?.id;
    for (const [id, tile] of this.tiles) {
      tile.tabIndex = id === home ? 0 : -1;
    }
  }

  private step(event: KeyboardEvent): void {
    const step: ((columns: number) => number) | undefined = steps[event.key];
    if (!step || this.shown.length === 0) {
      return;
    }
    event.preventDefault();
    const current: number = this.shown.findIndex(
      ({ id }) => id === this.selected,
    );
    const next: number = Math.max(
      0,
      Math.min(
        this.shown.length - 1,
        (current < 0 ? 0 : current) + step(this.columns),
      ),
    );
    const { id } = this.shown[next];
    this.onSelect(id);
    this.tiles.get(id)?.focus();
  }
}
