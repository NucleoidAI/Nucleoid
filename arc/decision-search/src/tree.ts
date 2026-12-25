import { DecisionSearchError } from "./errors.ts";
import type { Json } from "./json.ts";

export interface Node<T = unknown> {
  readonly description: Json;
  readonly children?: readonly Node<T>[];
  readonly data?: T;
}

interface Place<T> {
  readonly parent: Node<T> | undefined;
  readonly depth: number;
  readonly order: number;
}

interface Visit<T> {
  readonly node: Node<T>;
  readonly parent: Node<T> | undefined;
  readonly depth: number;
}

export function isLeaf(node: Node): boolean {
  return node.children === undefined;
}

export class Tree<T = unknown> {
  readonly roots: readonly Node<T>[];
  readonly height: number;
  private readonly places = new Map<Node<T>, Place<T>>();

  constructor(roots: readonly Node<T>[]) {
    this.roots = roots;
    let height = 0;
    const pending: Visit<T>[] = roots
      .map((node): Visit<T> => ({ node, parent: undefined, depth: 1 }))
      .reverse();
    for (
      let visit = pending.pop();
      visit !== undefined;
      visit = pending.pop()
    ) {
      const { node, parent, depth } = visit;
      if (this.places.has(node)) {
        throw new DecisionSearchError(
          "configuration",
          "A node appears more than once in the tree",
        );
      }
      this.places.set(node, { parent, depth, order: this.places.size });
      height = Math.max(height, depth);
      for (const child of (node.children ?? []).toReversed()) {
        pending.push({ node: child, parent: node, depth: depth + 1 });
      }
    }
    this.height = height;
  }

  get size(): number {
    return this.places.size;
  }

  has(node: Node<T>): boolean {
    return this.places.has(node);
  }

  parent(node: Node<T>): Node<T> | undefined {
    return this.place(node).parent;
  }

  depth(node: Node<T>): number {
    return this.place(node).depth;
  }

  order(node: Node<T>): number {
    return this.place(node).order;
  }

  ancestors(node: Node<T>): Node<T>[] {
    const path: Node<T>[] = [];
    for (
      let parent = this.parent(node);
      parent !== undefined;
      parent = this.parent(parent)
    ) {
      path.push(parent);
    }
    return path.reverse();
  }

  inOrder(nodes: Iterable<Node<T>>): Node<T>[] {
    return [...new Set(nodes)].sort(
      (first, second) => this.order(first) - this.order(second),
    );
  }

  private place(node: Node<T>): Place<T> {
    const place = this.places.get(node);
    if (place === undefined) {
      throw new DecisionSearchError(
        "configuration",
        "A node is not part of the tree",
      );
    }
    return place;
  }
}
