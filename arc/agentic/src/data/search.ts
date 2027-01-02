import { DecisionSearch, openRouter, Tree, type Json } from "decision-search";
import { countChanges, type ChangeCounts } from "../domain/change.ts";
import type { ArcPair } from "../domain/model.ts";
import type { Example } from "./library.ts";

export interface RelatedExample {
  readonly id: string;
  readonly closest: number | undefined;
  readonly relevance: number;
  readonly changes: ChangeCounts;
}

export interface SearchUsage {
  readonly requests: number;
  readonly input: number | undefined;
  readonly cost: number | undefined;
}

export interface SearchResult {
  readonly related: readonly RelatedExample[];
  readonly usage: SearchUsage;
}

export interface SearchSettings {
  readonly model: string;
  readonly relevance: number;
  readonly results: number | null;
}

export interface ExampleSearch {
  readonly settings: SearchSettings;
  search(
    train: readonly ArcPair[],
    examples: readonly Example[],
  ): Promise<SearchResult>;
}

const SHORTLIST = 10;
const TIMEOUT = 30_000;

function describe(pairs: readonly ArcPair[]): Json {
  return { pairs: pairs.map(({ input, output }) => ({ input, output })) };
}

function pairsOf({ dataset }: Example): ArcPair[] {
  return dataset.dataset.map(({ input_matrix, output_matrix }) => ({
    input: input_matrix,
    output: output_matrix,
  }));
}

function changesIn({ dataset }: Example): ChangeCounts {
  return countChanges(dataset.dataset.flatMap(({ instances }) => instances));
}

export class DecisionModelSearch implements ExampleSearch {
  constructor(
    readonly settings: SearchSettings,
    private readonly apiKey: string | undefined,
  ) {}

  async search(
    train: readonly ArcPair[],
    examples: readonly Example[],
  ): Promise<SearchResult> {
    const { model, relevance, results } = this.settings;
    if (!this.apiKey) throw new Error("OPENROUTER_API_KEY is not set");
    const { hits, spending } = await new DecisionSearch<Example>({
      model: openRouter({ apiKey: this.apiKey, model }),
      tree: new Tree(
        examples.map((example) => ({
          description: describe(pairsOf(example)),
          data: example,
        })),
      ),
      leaves: {
        relevance,
        ...(results === null ? {} : { keep: Math.max(results, SHORTLIST) }),
      },
      rerank: { shortlist: examples.length },
    }).search(describe(train), { signal: AbortSignal.timeout(TIMEOUT) });

    return {
      related: hits
        .slice(0, results ?? hits.length)
        .flatMap(({ node: { data }, choice, probability }): RelatedExample[] =>
          data
            ? [
                {
                  id: data.id,
                  closest: choice,
                  relevance: probability,
                  changes: changesIn(data),
                },
              ]
            : [],
        ),
      usage: {
        requests: spending.requests,
        input: spending.inputTokens,
        cost: spending.cost,
      },
    };
  }
}
