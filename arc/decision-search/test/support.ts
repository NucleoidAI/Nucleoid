import assert from "node:assert/strict";
import { once } from "node:events";
import {
  createServer,
  type IncomingHttpHeaders,
  type IncomingMessage,
  type ServerResponse,
} from "node:http";
import { json } from "node:stream/consumers";
import type { TestContext } from "node:test";
import { setImmediate } from "node:timers/promises";
import * as z from "zod";
import {
  DecisionSearch,
  DecisionSearchError,
  Tree,
  type Answer,
  type DecideOptions,
  type DecisionModel,
  type DecisionRequest,
  type FailureCode,
  type Hit,
  type Json,
  type Node,
  type Question,
  type SearchSettings,
  type StageReport,
  type Usage,
} from "../src/index.ts";

export const QUERY = "How do I set the password?";

const ContextSchema = z.strictObject({
  query: z.json(),
  candidates: z.array(
    z.union([
      z.strictObject({ under: z.array(z.json()) }),
      z.strictObject({ candidate: z.int(), description: z.string() }),
    ]),
  ),
});

export type Settings = Omit<SearchSettings, "model" | "tree">;
export type Table = Readonly<Record<string, number>>;
export type Relevance =
  Table | ((description: string, request: number) => number);

export interface Script {
  readonly relevance?: Relevance;
  readonly shares?: Table;
  readonly usage?: Usage;
}

export interface ScriptedModel extends DecisionModel {
  readonly requests: readonly DecisionRequest[];
  readonly options: readonly (DecideOptions | undefined)[];
}

export interface Received {
  readonly method: string | undefined;
  readonly url: string | undefined;
  readonly headers: IncomingHttpHeaders;
  readonly body: unknown;
}

export interface Reply {
  readonly status?: number;
  readonly headers?: Readonly<Record<string, string>>;
  readonly body: unknown;
}

export interface StandIn {
  readonly url: string;
  readonly received: readonly Received[];
}

export function branch(
  description: string,
  ...children: readonly (string | Node<string>)[]
): Node<string> {
  return {
    description,
    children: children.map((child) =>
      typeof child === "string" ? leaf(child) : child,
    ),
  };
}

export function leaf(description: string): Node<string> {
  return { description };
}

export function named(nodes: readonly Node[], description: string): Node {
  const found = nodes
    .flatMap((node) => [node, ...descendants(node)])
    .find((node) => node.description === description);
  assert(found !== undefined, `There is no node ${description}`);
  return found;
}

export function numbers(count: number, prefix = ""): string[] {
  return Array.from({ length: count }, (_, index) => `${prefix}${index + 1}`);
}

function descendants(node: Node): Node[] {
  return (node.children ?? []).flatMap((child) => [
    child,
    ...descendants(child),
  ]);
}

function numbered({ state }: DecisionRequest): Map<string, string> {
  return new Map(
    ContextSchema.parse(state).candidates.flatMap(
      (entry): [string, string][] =>
        "candidate" in entry
          ? [[`c${entry.candidate}`, entry.description]]
          : [],
    ),
  );
}

export function shown(request: DecisionRequest): string[] {
  return [...numbered(request).values()];
}

export function scripted(script: Script = {}): ScriptedModel {
  const { relevance = {}, shares = {}, usage } = script;
  const requests: DecisionRequest[] = [];
  const options: (DecideOptions | undefined)[] = [];
  const probability = (description: string): number =>
    typeof relevance === "function"
      ? relevance(description, requests.length)
      : (relevance[description] ?? 0);

  const answer = (
    id: string,
    question: Question,
    descriptions: ReadonlyMap<string, string>,
  ): Answer => {
    if (question.type === "noul") {
      return { type: "noul", noul: probability(descriptions.get(id) ?? "") };
    }
    const probabilities = Object.fromEntries(
      Object.keys(question.criteria).map((option) => [
        option,
        shares[descriptions.get(option) ?? ""] ?? 0,
      ]),
    );
    const [best] = Object.entries(probabilities).toSorted(
      ([, first], [, second]) => second - first,
    );
    assert(best !== undefined, "The choice has no options");
    return { type: "choice", choice: best[0], probabilities };
  };

  return {
    requests,
    options,
    decide: (request, given) => {
      requests.push(request);
      options.push(given);
      const descriptions = numbered(request);
      const answers = Object.fromEntries(
        Object.entries(request.questions).map(([id, question]) => [
          id,
          answer(id, question, descriptions),
        ]),
      );
      return Promise.resolve({
        answers,
        ...(usage === undefined ? {} : { usage }),
      });
    },
  };
}

export function searchOf(
  model: DecisionModel,
  corpus: readonly Node[],
  settings: Settings = {},
): DecisionSearch {
  return new DecisionSearch({ model, tree: new Tree(corpus), ...settings });
}

export function described(nodes: readonly { readonly node: Node }[]): Json[] {
  return nodes.map(({ node }) => node.description);
}

export function outline(stages: readonly StageReport[]): Json[] {
  return stages.map(({ kind, depth, candidates, kept }) => [
    kind,
    depth,
    candidates,
    described(kept),
  ]);
}

export function row({ node, probability, score, choice }: Hit): unknown[] {
  return [node.description, probability, score, choice];
}

export function failure(
  code: FailureCode,
  message: string | RegExp,
  status?: number,
): Readonly<Record<string, unknown>> {
  return { name: "DecisionSearchError", code, message, status };
}

export async function causeOf(promise: Promise<unknown>): Promise<string> {
  const error: unknown = await promise.then(
    () => undefined,
    (reason: unknown) => reason,
  );
  assert(error instanceof DecisionSearchError);
  assert(error.cause instanceof Error);
  return error.cause.name;
}

export function randomBetween(
  seed: number,
): (least: number, most: number) => number {
  let state = seed;
  return (least, most) => {
    state = (state * 48_271) % 2_147_483_647;
    return least + (state % (most - least + 1));
  };
}

export async function turns(count: number): Promise<void> {
  for (let turn = 0; turn < count; turn++) await setImmediate();
}

export async function until(condition: () => boolean): Promise<void> {
  for (let turn = 0; turn < 10_000 && !condition(); turn++) await turns(1);
  assert(condition(), `This never came true: ${condition.toString()}`);
}

export async function serve(
  context: TestContext,
  reply: (
    received: Received,
    count: number,
  ) => Reply | undefined | Promise<Reply>,
): Promise<StandIn> {
  const received: Received[] = [];
  const handle = async (
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> => {
    const { method, url, headers } = request;
    const entry: Received = { method, url, headers, body: await json(request) };
    received.push(entry);
    const answer = await reply(entry, received.length);
    if (answer === undefined) return;
    const { status = 200, body } = answer;
    response.writeHead(status, answer.headers);
    response.end(typeof body === "string" ? body : JSON.stringify(body));
  };
  const server = createServer((request, response) => {
    void handle(request, response);
  });
  context.after(() => {
    server.closeAllConnections();
    server.close();
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const address = server.address();
  assert(typeof address === "object" && address !== null);
  return { url: `http://127.0.0.1:${address.port}`, received };
}
