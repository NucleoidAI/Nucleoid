import type { Node } from "./tree.ts";

export class Notepad<T = unknown> {
  private noted: readonly Node<T>[] = [];

  get latest(): Node<T> | undefined {
    return this.noted[0];
  }

  note(node: Node<T>): void {
    this.noted = [node, ...this.noted.filter((other) => other !== node)];
  }

  recent(count: number): readonly Node<T>[] {
    return this.noted.slice(0, count);
  }

  clear(): void {
    this.noted = [];
  }
}
