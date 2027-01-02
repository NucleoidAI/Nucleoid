import {
  everything,
  keeper,
  type Budget,
  type Judged,
  type Keep,
} from "./budget.ts";
import { defined } from "./defined.ts";
import { DecisionSearchError, positiveInteger } from "./errors.ts";
import type { Json } from "./json.ts";
import {
  chooseBest,
  judgeRelevance,
  type RequestLimit,
  type Setting,
} from "./judge.ts";
import { limiter } from "./limiter.ts";
import type { DecisionModel } from "./model.ts";
import { structured, type Prompt } from "./prompt.ts";
import { combine, NOTHING, type Spending } from "./spending.ts";
import { isLeaf, type Node, type Tree } from "./tree.ts";

export const DEFAULT_KEEP = 10;
export const DEFAULT_SHORTLIST = 20;
export const DEFAULT_CONCURRENCY = 8;

const INCLUDED_SCORE = 1;

export type Expand<T = unknown> = (
  kept: Judged<T>,
  rank: number,
) => readonly Node<T>[];

export interface Stage<T = unknown> {
  readonly relevance?: number;
  readonly keep?: Budget<T>;
  readonly request?: RequestLimit;
  readonly rescore?: number;
  readonly inherit?: boolean;
  readonly prompt?: Partial<Prompt>;
}

export interface Level<T = unknown> extends Stage<T> {
  readonly expand?: Expand<T>;
}

export type Promotion = "order" | "first";

export interface Rerank {
  readonly shortlist?: number;
  readonly promote?: Promotion;
  readonly prompt?: Partial<Prompt>;
}

export interface SearchSettings<T = unknown> {
  readonly model: DecisionModel;
  readonly tree: Tree<T>;
  readonly levels?: readonly Level<T>[];
  readonly leaves?: Stage<T>;
  readonly rerank?: Rerank | false;
  readonly prompt?: Partial<Prompt>;
  readonly concurrency?: number;
}

export interface SearchOptions<T = unknown> {
  readonly include?: readonly Node<T>[];
  readonly signal?: AbortSignal;
}

export interface Hit<T = unknown> extends Judged<T> {
  readonly choice?: number;
}

export type StageKind = "level" | "leaves" | "rerank";

export interface StageReport<T = unknown> extends Spending {
  readonly kind: StageKind;
  readonly depth: number;
  readonly candidates: number;
  readonly kept: readonly Judged<T>[];
  readonly milliseconds: number;
}

export interface SearchResult<T = unknown> {
  readonly hits: readonly Hit<T>[];
  readonly stages: readonly StageReport<T>[];
  readonly spending: Spending;
  readonly milliseconds: number;
}

interface Judging<T> {
  readonly keep: Keep<T>;
  readonly request: RequestLimit;
  readonly rescore: number | undefined;
  readonly inherit: boolean;
  readonly prompt: Prompt;
}

interface Navigation<T> extends Judging<T> {
  readonly expand: Expand<T> | undefined;
}

interface Reranking {
  readonly shortlist: number;
  readonly promote: Promotion;
  readonly prompt: Prompt;
}

interface Ranking<T> {
  readonly ranked: readonly Judged<T>[];
  readonly spending: Spending;
}

interface Included<T> {
  readonly leaves: readonly Node<T>[];
  readonly groups: ReadonlyMap<number, readonly Node<T>[]>;
}

type Probabilities<T> = ReadonlyMap<Node<T>, number>;

function branches(node: Node): boolean {
  return (node.children?.length ?? 0) > 0;
}

function limitOf(request: RequestLimit = {}): RequestLimit {
  if (request.candidates !== undefined) {
    positiveInteger(request.candidates, "A request's candidates");
  }
  if (request.size !== undefined && !(request.size > 0)) {
    throw new DecisionSearchError(
      "configuration",
      "A request's size must be positive",
    );
  }
  return request;
}

function judging<T>(
  stage: Stage<T>,
  prompt: Prompt,
  fallback: Budget<T>,
): Judging<T> {
  return {
    keep: keeper(stage, fallback),
    request: limitOf(stage.request),
    rescore:
      stage.rescore === undefined
        ? undefined
        : positiveInteger(stage.rescore, "A rescore count"),
    inherit: stage.inherit ?? false,
    prompt: { ...prompt, ...stage.prompt },
  };
}

function navigation<T>(level: Level<T>, prompt: Prompt): Navigation<T> {
  return { ...judging(level, prompt, DEFAULT_KEEP), expand: level.expand };
}

function reranking(rerank: Rerank, prompt: Prompt): Reranking {
  return {
    shortlist: positiveInteger(
      rerank.shortlist ?? DEFAULT_SHORTLIST,
      "A shortlist",
    ),
    promote: rerank.promote ?? "order",
    prompt: { ...prompt, ...rerank.prompt },
  };
}

function report<T>(
  kind: StageKind,
  depth: number,
  candidates: number,
  kept: readonly Judged<T>[],
  began: number,
  spending: Spending,
): StageReport<T> {
  return {
    kind,
    depth,
    candidates,
    kept,
    milliseconds: performance.now() - began,
    ...spending,
  };
}

function held<T>(
  kept: readonly Judged<T>[],
  ranked: readonly Judged<T>[],
  forced: readonly Node<T>[],
): Judged<T>[] {
  const nodes = new Set(kept.map(({ node }) => node));
  const added = forced
    .filter((node) => !nodes.has(node))
    .map(
      (node): Judged<T> =>
        ranked.find((judged) => judged.node === node) ?? {
          node,
          probability: INCLUDED_SCORE,
          score: INCLUDED_SCORE,
        },
    );
  return [...kept, ...added];
}

function chosenFirst<T>(
  head: readonly Judged<T>[],
  choice: Node<T>,
): Judged<T>[] {
  return [
    ...head.filter(({ node }) => node === choice),
    ...head.filter(({ node }) => node !== choice),
  ];
}

function byChoice<T>(
  head: readonly Judged<T>[],
  probabilities: Probabilities<T> | undefined,
): Judged<T>[] {
  if (probabilities === undefined) {
    throw new DecisionSearchError(
      "response",
      "The decision model gave no probabilities to order the shortlist by",
    );
  }
  return head.toSorted(
    (first, second) =>
      defined(probabilities.get(second.node)) -
      defined(probabilities.get(first.node)),
  );
}

function withChoice<T>(
  judged: Judged<T>,
  probabilities: Probabilities<T> | undefined,
): Hit<T> {
  const choice = probabilities?.get(judged.node);
  return choice === undefined ? judged : { ...judged, choice };
}

export class DecisionSearch<T = unknown> {
  private readonly model: DecisionModel;
  private readonly tree: Tree<T>;
  private readonly levels: readonly Navigation<T>[];
  private readonly deeper: Navigation<T>;
  private readonly leaves: Judging<T>;
  private readonly reranking: Reranking | undefined;
  private readonly concurrency: number;

  constructor(settings: SearchSettings<T>) {
    const prompt: Prompt = { ...structured, ...settings.prompt };
    const levels = (settings.levels ?? []).map((level) =>
      navigation(level, prompt),
    );
    this.model = settings.model;
    this.tree = settings.tree;
    this.levels = levels;
    this.deeper = levels.at(-1) ?? navigation({}, prompt);
    this.leaves = judging<T>(settings.leaves ?? {}, prompt, everything);
    this.reranking =
      settings.rerank === false
        ? undefined
        : reranking(settings.rerank ?? {}, prompt);
    this.concurrency = positiveInteger(
      settings.concurrency ?? DEFAULT_CONCURRENCY,
      "The concurrency",
    );
  }

  async search(
    query: Json,
    options: SearchOptions<T> = {},
  ): Promise<SearchResult<T>> {
    const started = performance.now();
    const { tree } = this;
    const run = limiter(this.concurrency);
    const setting = (prompt: Prompt): Setting<T> => ({
      model: this.model,
      tree,
      prompt,
      query,
      run,
      signal: options.signal,
    });
    const included = this.sort(options.include ?? []);
    const scores = new Map<Node<T>, number>();
    const waiting = new Set<Node<T>>(included.leaves);
    const stages: StageReport<T>[] = [];
    let reached: readonly Node<T>[] = tree.roots;

    for (let depth = 1; depth <= tree.height; depth++) {
      const level = this.levels[depth - 1] ?? this.deeper;
      const began = performance.now();
      const candidates = reached.filter(branches);
      for (const node of reached) if (isLeaf(node)) waiting.add(node);
      const { ranked, spending } = await this.rank(
        setting(level.prompt),
        candidates,
        level,
        scores,
      );
      const kept = held(
        level.keep(ranked, tree),
        ranked,
        included.groups.get(depth) ?? [],
      );
      for (const { node, score } of kept) scores.set(node, score);
      if (candidates.length > 0) {
        stages.push(
          report("level", depth, candidates.length, kept, began, spending),
        );
      }
      reached = kept.flatMap((judged, rank) =>
        this.expand(level, judged, rank),
      );
    }

    const candidates = tree.inOrder(waiting);
    const began = performance.now();
    const { ranked, spending } = await this.rank(
      setting(this.leaves.prompt),
      candidates,
      this.leaves,
      scores,
    );
    const results = this.leaves.keep(ranked, tree);
    const depth = candidates.reduce(
      (deepest, node) => Math.max(deepest, tree.depth(node)),
      0,
    );
    if (candidates.length > 0) {
      stages.push(
        report("leaves", depth, candidates.length, results, began, spending),
      );
    }
    const hits = await this.rerank(setting, results, depth, stages);
    return {
      hits,
      stages,
      spending: combine(stages),
      milliseconds: performance.now() - started,
    };
  }

  private sort(include: readonly Node<T>[]): Included<T> {
    const leaves: Node<T>[] = [];
    const groups = new Map<number, Node<T>[]>();
    for (const node of new Set(include)) {
      const depth = this.tree.depth(node);
      if (isLeaf(node)) leaves.push(node);
      else groups.set(depth, [...(groups.get(depth) ?? []), node]);
    }
    return { leaves, groups };
  }

  private weight(
    node: Node<T>,
    stage: Judging<T>,
    scores: Probabilities<T>,
  ): number {
    const parent = stage.inherit ? this.tree.parent(node) : undefined;
    return parent === undefined ? 1 : (scores.get(parent) ?? 1);
  }

  private async rank(
    setting: Setting<T>,
    candidates: readonly Node<T>[],
    stage: Judging<T>,
    scores: Probabilities<T>,
  ): Promise<Ranking<T>> {
    if (candidates.length === 0) return { ranked: [], spending: NOTHING };
    const order = (probabilities: Probabilities<T>): Judged<T>[] =>
      [...probabilities]
        .map(([node, probability]): Judged<T> => ({
          node,
          probability,
          score: probability * this.weight(node, stage, scores),
        }))
        .sort(
          (first, second) =>
            second.score - first.score ||
            this.tree.order(first.node) - this.tree.order(second.node),
        );
    const pooled = await judgeRelevance(setting, candidates, stage.request);
    const ranked = order(pooled.probabilities);
    if (stage.rescore === undefined || pooled.spending.requests < 2) {
      return { ranked, spending: pooled.spending };
    }
    const head = ranked.slice(0, stage.rescore);
    const together = await judgeRelevance(
      setting,
      head.map(({ node }) => node),
    );
    return {
      ranked: [...order(together.probabilities), ...ranked.slice(head.length)],
      spending: combine([pooled.spending, together.spending]),
    };
  }

  private expand(
    level: Navigation<T>,
    kept: Judged<T>,
    rank: number,
  ): readonly Node<T>[] {
    if (level.expand === undefined) return kept.node.children ?? [];
    const children = level.expand(kept, rank);
    if (children.some((child) => this.tree.parent(child) !== kept.node)) {
      throw new DecisionSearchError(
        "configuration",
        "A level's expand must return children of the kept node",
      );
    }
    return children;
  }

  private async rerank(
    setting: (prompt: Prompt) => Setting<T>,
    results: readonly Judged<T>[],
    depth: number,
    stages: StageReport<T>[],
  ): Promise<readonly Hit<T>[]> {
    const { reranking } = this;
    if (reranking === undefined || results.length < 2) return results;
    const began = performance.now();
    const head = results.slice(0, reranking.shortlist);
    const { choice, probabilities, spending } = await chooseBest(
      setting(reranking.prompt),
      head.map(({ node }) => node),
    );
    const ordered =
      reranking.promote === "first"
        ? chosenFirst(head, choice)
        : byChoice(head, probabilities);
    const chosen = ordered.map((judged) => withChoice(judged, probabilities));
    stages.push(report("rerank", depth, head.length, chosen, began, spending));
    return [...chosen, ...results.slice(head.length)];
  }
}
