import { defined } from "./defined.ts";
import { DecisionSearchError } from "./errors.ts";
import type { Json } from "./json.ts";
import type { Limiter } from "./limiter.ts";
import type {
  Answer,
  DecideOptions,
  DecisionModel,
  Question,
} from "./model.ts";
import type { Candidate, Group, Prompt } from "./prompt.ts";
import { combine, spent, type Spending } from "./spending.ts";
import type { Node, Tree } from "./tree.ts";

export interface RequestLimit {
  readonly candidates?: number;
  readonly size?: number;
}

export interface Setting<T> {
  readonly model: DecisionModel;
  readonly tree: Tree<T>;
  readonly prompt: Prompt;
  readonly query: Json;
  readonly run: Limiter;
  readonly signal: AbortSignal | undefined;
}

export interface Relevance<T> {
  readonly probabilities: ReadonlyMap<Node<T>, number>;
  readonly spending: Spending;
}

export interface Selection<T> {
  readonly choice: Node<T>;
  readonly probabilities: ReadonlyMap<Node<T>, number> | undefined;
  readonly spending: Spending;
}

interface Run<T> {
  readonly parent: Node<T> | undefined;
  readonly path: readonly Json[];
  readonly members: Node<T>[];
}

interface Listing<T> {
  readonly groups: readonly Group[];
  readonly numbered: readonly Node<T>[];
}

type Answers = Readonly<Record<string, Answer>>;

const BEST = "best";

function label(number: number): string {
  return `c${number}`;
}

function optionsOf(signal: AbortSignal | undefined): DecideOptions {
  return signal === undefined ? {} : { signal };
}

function kind(answer: Answer | undefined): string {
  return answer === undefined ? "no answer" : `a ${answer.type} answer`;
}

function within(value: number | undefined): value is number {
  return value !== undefined && value >= 0 && value <= 1;
}

function pathTo<T>(tree: Tree<T>, parent: Node<T> | undefined): Json[] {
  return parent === undefined
    ? []
    : [...tree.ancestors(parent), parent].map(({ description }) => description);
}

function runsOf<T>(tree: Tree<T>, ordered: readonly Node<T>[]): Run<T>[] {
  const runs: Run<T>[] = [];
  for (const node of ordered) {
    const parent = tree.parent(node);
    const last = runs.at(-1);
    if (last !== undefined && last.parent === parent) last.members.push(node);
    else runs.push({ parent, path: pathTo(tree, parent), members: [node] });
  }
  return runs;
}

function width(node: Node): number {
  return JSON.stringify(node.description).length;
}

function partsOf(
  widths: readonly number[],
  most: number,
  widest: number,
): number {
  let parts = 1;
  let count = 0;
  let size = 0;
  for (const extent of widths) {
    if (count > 0 && (count + 1 > most || size + extent > widest)) {
      parts += 1;
      count = 0;
      size = 0;
    }
    count += 1;
    size += extent;
  }
  return parts;
}

function pack<T>(runs: readonly Run<T>[], limit: RequestLimit): Run<T>[][] {
  const most = limit.candidates ?? Infinity;
  const widest = limit.size ?? Infinity;
  const requests: Run<T>[][] = [];
  let request: Run<T>[] = [];
  let count = 0;
  let size = 0;
  const fits = (candidates: number, extent: number): boolean =>
    count + candidates <= most && size + extent <= widest;
  const flush = (): void => {
    if (request.length > 0) requests.push(request);
    request = [];
    count = 0;
    size = 0;
  };

  for (const { parent, path, members } of runs) {
    const widths = members.map(width);
    const total = widths.reduce((sum, extent) => sum + extent, 0);
    if (members.length <= most && total <= widest) {
      if (!fits(members.length, total)) flush();
      request.push({ parent, path, members });
      count += members.length;
      size += total;
      continue;
    }
    flush();
    let partsLeft = partsOf(widths, most, widest);
    let even = Math.ceil(members.length / partsLeft);
    let part: Node<T>[] = [];
    for (const [index, member] of members.entries()) {
      const extent = defined(widths[index]);
      if (part.length >= even || (part.length > 0 && !fits(1, extent))) {
        flush();
        part = [];
        partsLeft = Math.max(partsLeft - 1, 1);
        even = Math.ceil((members.length - index) / partsLeft);
      }
      if (part.length === 0) request.push({ parent, path, members: part });
      part.push(member);
      count += 1;
      size += extent;
    }
  }
  flush();
  return requests;
}

function list<T>(runs: readonly Run<T>[]): Listing<T> {
  let number = 0;
  const groups = runs.map(({ path, members }): Group => ({
    path,
    candidates: members.map(({ description }): Candidate => {
      number += 1;
      return { number, description };
    }),
  }));
  return { groups, numbered: runs.flatMap(({ members }) => members) };
}

function yes(answers: Answers, id: string): number {
  const answer = answers[id];
  if (answer?.type !== "noul" || !within(answer.noul)) {
    throw new DecisionSearchError(
      "response",
      `The decision model gave ${kind(answer)} instead of a probability to question ${id}`,
    );
  }
  return answer.noul;
}

function share(
  probabilities: Readonly<Record<string, number>>,
  id: string,
): number {
  const value = probabilities[id];
  if (!within(value)) {
    throw new DecisionSearchError(
      "response",
      `The decision model gave no probability to option ${id}`,
    );
  }
  return value;
}

async function judge<T>(
  setting: Setting<T>,
  runs: readonly Run<T>[],
): Promise<Relevance<T>> {
  const { groups, numbered } = list(runs);
  const questions = Object.fromEntries(
    numbered.map((_, index): [string, Question] => [
      label(index + 1),
      { type: "noul", instructions: setting.prompt.relevant(index + 1) },
    ]),
  );
  const { answers, usage } = await setting.model.decide(
    { state: setting.prompt.context(setting.query, groups), questions },
    optionsOf(setting.signal),
  );
  return {
    probabilities: new Map(
      numbered.map((node, index): [Node<T>, number] => [
        node,
        yes(answers, label(index + 1)),
      ]),
    ),
    spending: spent(usage),
  };
}

export async function judgeRelevance<T>(
  setting: Setting<T>,
  candidates: Iterable<Node<T>>,
  limit: RequestLimit = {},
): Promise<Relevance<T>> {
  const { tree, run } = setting;
  const requests = pack(runsOf(tree, tree.inOrder(candidates)), limit);
  const answered = await Promise.all(
    requests.map((runs) => run(() => judge(setting, runs))),
  );
  return {
    probabilities: new Map(
      answered.flatMap(({ probabilities }) => [...probabilities]),
    ),
    spending: combine(answered.map(({ spending }) => spending)),
  };
}

export async function chooseBest<T>(
  setting: Setting<T>,
  shortlist: Iterable<Node<T>>,
): Promise<Selection<T>> {
  const { tree, prompt, run } = setting;
  const { groups, numbered } = list(runsOf(tree, tree.inOrder(shortlist)));
  const labelled = numbered.map((node, index): [string, Node<T>] => [
    label(index + 1),
    node,
  ]);
  const criteria = Object.fromEntries(
    labelled.map(([id], index): [string, Json] => [
      id,
      prompt.option(index + 1),
    ]),
  );
  const { answers, usage } = await run(() =>
    setting.model.decide(
      {
        state: prompt.context(setting.query, groups),
        questions: {
          [BEST]: { type: "choice", instructions: prompt.best(), criteria },
        },
      },
      optionsOf(setting.signal),
    ),
  );
  const answer = answers[BEST];
  const choice =
    answer?.type === "choice"
      ? new Map(labelled).get(answer.choice)
      : undefined;
  if (answer?.type !== "choice" || choice === undefined) {
    throw new DecisionSearchError(
      "response",
      `The decision model gave ${kind(answer)} instead of one of the offered options`,
    );
  }
  const { probabilities } = answer;
  return {
    choice,
    probabilities:
      probabilities === undefined
        ? undefined
        : new Map(
            labelled.map(([id, node]): [Node<T>, number] => [
              node,
              share(probabilities, id),
            ]),
          ),
    spending: spent(usage),
  };
}
