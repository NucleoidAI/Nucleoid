import { DecisionSearchError, positiveInteger } from "./errors.ts";
import type { Node, Tree } from "./tree.ts";

export interface Judged<T = unknown> {
  readonly node: Node<T>;
  readonly probability: number;
  readonly score: number;
}

export type Keep<T = unknown> = (
  ranked: readonly Judged<T>[],
  tree: Tree<T>,
) => readonly Judged<T>[];

export type Budget<T = unknown> = number | Keep<T>;

interface Limits<T> {
  readonly relevance?: number;
  readonly keep?: Budget<T>;
}

function probability(value: number, name: string): number {
  if (!(value >= 0 && value <= 1)) {
    throw new DecisionSearchError(
      "configuration",
      `${name} must be a probability between 0 and 1`,
    );
  }
  return value;
}

function atLeast<T>(score: number, name: string): Keep<T> {
  const least = probability(score, name);
  return (ranked) => ranked.filter((judged) => judged.score >= least);
}

export function everything<T>(
  ranked: readonly Judged<T>[],
): readonly Judged<T>[] {
  return ranked;
}

export function top<T = unknown>(count: number): Keep<T> {
  const most = positiveInteger(count, "A budget");
  return (ranked) => ranked.slice(0, most);
}

export function topPerParent<T = unknown>(count: number): Keep<T> {
  const most = positiveInteger(count, "A budget");
  return (ranked, tree) => {
    const taken = new Map<Node<T> | undefined, number>();
    return ranked.filter(({ node }) => {
      const parent = tree.parent(node);
      const before = taken.get(parent) ?? 0;
      taken.set(parent, before + 1);
      return before < most;
    });
  };
}

export function above<T = unknown>(threshold: number): Keep<T> {
  return atLeast(threshold, "A threshold");
}

export function topWithRunnerUpBelow<T = unknown>(threshold: number): Keep<T> {
  const sure = probability(threshold, "A threshold");
  return (ranked) => {
    const [first] = ranked;
    return ranked.slice(0, first !== undefined && first.score < sure ? 2 : 1);
  };
}

export function keeper<T>(
  { relevance, keep }: Limits<T>,
  fallback: Budget<T>,
): Keep<T> {
  const budget = keep ?? (relevance === undefined ? fallback : everything);
  const most = typeof budget === "number" ? top<T>(budget) : budget;
  if (relevance === undefined) return most;
  const relevant = atLeast<T>(relevance, "A relevance");
  return (ranked, tree) => most(relevant(ranked, tree), tree);
}
