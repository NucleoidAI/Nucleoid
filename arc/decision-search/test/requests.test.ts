import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { setImmediate } from "node:timers/promises";
import {
  DEFAULT_CONCURRENCY,
  type Answer,
  type DecisionModel,
  type Node,
  type Prompt,
  type RequestLimit,
} from "../src/index.ts";
import {
  branch,
  described,
  failure,
  leaf,
  numbers,
  QUERY,
  randomBetween,
  row,
  scripted,
  searchOf,
  shown,
  type Settings,
} from "./support.ts";

const HELP = [branch("Router", "Set the password", "Set the name")];

function yesOrNo(candidate: number): unknown {
  return {
    type: "noul",
    instructions: { operation: "is_relevant", candidate, to: "query" },
  };
}

async function asked(
  corpus: readonly Node[],
  settings: Settings,
): Promise<string[][]> {
  const model = scripted();
  await searchOf(model, corpus, { rerank: false, ...settings }).search(QUERY);
  return model.requests.map(shown);
}

describe("the requests of a search", () => {
  it("ask about each candidate, then for one choice", async () => {
    const model = scripted();
    await searchOf(model, HELP).search(QUERY);
    const passages = {
      query: QUERY,
      candidates: [
        { under: ["Router"] },
        { candidate: 1, description: "Set the password" },
        { candidate: 2, description: "Set the name" },
      ],
    };
    assert.deepEqual(model.requests, [
      {
        state: {
          query: QUERY,
          candidates: [{ candidate: 1, description: "Router" }],
        },
        questions: { c1: yesOrNo(1) },
      },
      { state: passages, questions: { c1: yesOrNo(1), c2: yesOrNo(2) } },
      {
        state: passages,
        questions: {
          best: {
            type: "choice",
            instructions: {
              operation: "select_most_relevant",
              from: "candidates",
              to: "query",
            },
            criteria: { c1: { candidate: 1 }, c2: { candidate: 2 } },
          },
        },
      },
    ]);
  });

  it("name all ancestors before each run of candidates", async () => {
    const model = scripted();
    const corpus = [
      leaf("Contact"),
      branch("Router", branch("Wi-Fi", "Name"), "Imprint"),
    ];
    await searchOf(model, corpus, { rerank: false }).search(QUERY);
    assert.deepEqual(model.requests.at(-1)?.state, {
      query: QUERY,
      candidates: [
        { under: [] },
        { candidate: 1, description: "Contact" },
        { under: ["Router", "Wi-Fi"] },
        { candidate: 2, description: "Name" },
        { under: ["Router"] },
        { candidate: 3, description: "Imprint" },
      ],
    });
  });

  it("list the candidates in the order of the tree, not by score", async () => {
    const model = scripted({
      relevance: { "Set the password": 0.1, "Set the name": 0.9 },
    });
    await searchOf(model, HELP).search(QUERY);
    assert.deepEqual(model.requests.map(shown), [
      ["Router"],
      ["Set the password", "Set the name"],
      ["Set the password", "Set the name"],
    ]);
  });

  it("carry any JSON value as the query", async () => {
    const model = scripted();
    const query = { turns: ["Hello", QUERY], language: null };
    await searchOf(model, [leaf("a")]).search(query);
    assert.deepEqual(model.requests[0]?.state, {
      query,
      candidates: [{ candidate: 1, description: "a" }],
    });
  });

  it("carry the signal of the search, when it has one", async () => {
    const { signal } = new AbortController();
    const model = scripted();
    const search = searchOf(model, HELP);
    await search.search(QUERY, { signal });
    await search.search(QUERY);
    assert.deepEqual(
      model.options.map((options) => options?.signal === signal),
      [true, true, true, false, false, false],
    );
    assert.deepEqual(model.options.slice(3), [{}, {}, {}]);
  });
});

describe("a limit for one request", () => {
  async function split(
    descriptions: readonly string[],
    request: RequestLimit,
  ): Promise<number[]> {
    const requests = await asked(descriptions.map(leaf), {
      leaves: { request },
    });
    assert.deepEqual(requests.flat(), descriptions);
    return requests.map((shares) => shares.length);
  }

  it("spreads too many candidates evenly", async () => {
    assert.deepEqual(await split(numbers(40), { candidates: 40 }), [40]);
    assert.deepEqual(await split(numbers(41), { candidates: 40 }), [21, 20]);
    assert.deepEqual(await split(numbers(5), { candidates: 2 }), [2, 2, 1]);
    assert.deepEqual(await split(numbers(7), { candidates: 3 }), [3, 2, 2]);
    assert.deepEqual(await split(numbers(3), { candidates: 1 }), [1, 1, 1]);
  });

  it("spreads too many characters evenly as well", async () => {
    assert.deepEqual(await split(numbers(5), { size: 12 }), [3, 2]);
    assert.deepEqual(await split(numbers(4), { size: 6 }), [2, 2]);
  });

  it("gives a description beyond the size a request of its own", async () => {
    const long = "x".repeat(20);
    const limit = { candidates: 4, size: 12 };
    assert.deepEqual(await split([long, ...numbers(6)], limit), [1, 3, 3]);
    assert.deepEqual(await split(["1", "2", long, "3"], limit), [2, 1, 1]);
  });

  it("keeps the children of one parent together where they fit", async () => {
    const corpus = [
      branch("A", ...numbers(2, "a.")),
      branch("B", ...numbers(2, "b.")),
      branch("C", ...numbers(1, "c.")),
      branch("D", ...numbers(5, "d.")),
      branch("E", ...numbers(1, "e.")),
    ];
    const [, ...requests] = await asked(corpus, {
      leaves: { request: { candidates: 3 } },
    });
    assert.deepEqual(requests, [
      ["a.1", "a.2"],
      ["b.1", "b.2", "c.1"],
      ["d.1", "d.2", "d.3"],
      ["d.4", "d.5", "e.1"],
    ]);
  });

  it("counts the characters of the descriptions as JSON", async () => {
    const [first, second, third] = ["123456", "abcdef", "ABCDEF"];
    const requests = (size: number): Promise<string[][]> =>
      asked([first, second, third].map(leaf), {
        leaves: { request: { size } },
      });
    assert.deepEqual(await requests(24), [[first, second, third]]);
    assert.deepEqual(await requests(23), [[first, second], [third]]);
    assert.deepEqual(await requests(15), [[first], [second], [third]]);
    assert.deepEqual(await requests(1), [[first], [second], [third]]);
  });

  it("is never exceeded, and never breaks up what fits", async () => {
    const between = randomBetween(11);
    const width = (descriptions: readonly string[]): number =>
      descriptions.reduce((sum, text) => sum + JSON.stringify(text).length, 0);
    for (let trial = 0; trial < 300; trial++) {
      const candidates = between(1, 6);
      const size = between(1, 60);
      const families = numbers(between(1, 6)).map((parent) =>
        numbers(between(1, 9), `${parent}.`).map((name) =>
          name.padEnd(between(1, 30), "x"),
        ),
      );
      const [, ...requests] = await asked(
        families.map((family) => branch("Parent", ...family)),
        { leaves: { request: { candidates, size } } },
      );
      assert.deepEqual(requests.flat(), families.flat());
      for (const request of requests) {
        assert(request.length <= candidates);
        assert(request.length === 1 || width(request) <= size);
      }
      for (const family of families) {
        const together = requests.some((request) =>
          family.every((description) => request.includes(description)),
        );
        const fits = family.length <= candidates && width(family) <= size;
        assert.equal(together, fits || family.length === 1);
      }
    }
  });

  it("numbers the candidates of every request from 1", async () => {
    const model = scripted({ relevance: { "1": 0.1, "2": 0.2, "3": 0.3 } });
    const search = searchOf(model, numbers(3).map(leaf), {
      leaves: { request: { candidates: 2 } },
      rerank: false,
    });
    const { hits, spending } = await search.search(QUERY);
    assert.deepEqual(
      model.requests.map(({ questions }) => Object.keys(questions)),
      [["c1", "c2"], ["c1"]],
    );
    assert.deepEqual(described(hits), ["3", "2", "1"]);
    assert.equal(spending.requests, 2);
  });

  it("sends only so many requests at the same time", async () => {
    const mostAtOnce = async (settings: Settings): Promise<number> => {
      const answering = scripted();
      let active = 0;
      let most = 0;
      const model: DecisionModel = {
        decide: async (request) => {
          active += 1;
          most = Math.max(most, active);
          await setImmediate();
          active -= 1;
          return answering.decide(request);
        },
      };
      await searchOf(model, numbers(12).map(leaf), {
        leaves: { request: { candidates: 1 } },
        ...settings,
      }).search(QUERY);
      return most;
    };
    assert.equal(await mostAtOnce({ concurrency: 3 }), 3);
    assert.equal(await mostAtOnce({}), DEFAULT_CONCURRENCY);
  });
});

describe("rescore", () => {
  const first: Record<string, number> = { a: 0.9, b: 0.8, c: 0.7, d: 0.6 };
  const again: Record<string, number> = { a: 0.1, b: 0.2 };
  const passages = ["a", "b", "c", "d"].map(leaf);

  it("judges the best again together, ahead of the others", async () => {
    const model = scripted({
      relevance: (description, request) =>
        (request <= 2 ? first : again)[description] ?? 0,
    });
    const search = searchOf(model, passages, {
      leaves: { request: { candidates: 2 }, rescore: 2 },
      rerank: false,
    });
    const { hits, stages } = await search.search(QUERY);
    assert.deepEqual(model.requests.map(shown), [
      ["a", "b"],
      ["c", "d"],
      ["a", "b"],
    ]);
    assert.deepEqual(hits.map(row), [
      ["b", 0.2, 0.2, undefined],
      ["a", 0.1, 0.1, undefined],
      ["c", 0.7, 0.7, undefined],
      ["d", 0.6, 0.6, undefined],
    ]);
    assert.equal(stages[0]?.requests, 3);
  });

  it("is left out after a single request", async () => {
    const model = scripted({ relevance: first });
    const search = searchOf(model, passages, {
      leaves: { request: { candidates: 4 }, rescore: 2 },
      rerank: false,
    });
    await search.search(QUERY);
    assert.equal(model.requests.length, 1);
  });
});

describe("a prompt", () => {
  async function sent(settings: Settings): Promise<unknown[]> {
    const requests: unknown[] = [];
    const model: DecisionModel = {
      decide: ({ state, questions }) => {
        const asking = Object.values(questions).map(
          ({ instructions, criteria }) => [instructions, criteria],
        );
        requests.push([state, ...asking]);
        const yes = { type: "noul", noul: 0.5 } as const;
        const best = { type: "choice", choice: "c1" } as const;
        return Promise.resolve({ answers: { c1: yes, c2: yes, best } });
      },
    };
    const search = searchOf(model, [branch("A", "a.1", "a.2")], {
      rerank: { promote: "first" },
      ...settings,
    });
    await search.search("q");
    return requests;
  }

  it("can be replaced for the whole search", async () => {
    const prompt: Prompt = {
      context: (query, groups) => ({
        asked: query,
        list: groups.flatMap(({ path, candidates }) =>
          candidates.map(({ number, description }) => [
            ...path,
            number,
            description,
          ]),
        ),
      }),
      relevant: (candidate) => `Is ${candidate} relevant?`,
      best: () => "Which one is best?",
      option: (candidate) => `Number ${candidate}`,
    };
    const passages = {
      asked: "q",
      list: [
        ["A", 1, "a.1"],
        ["A", 2, "a.2"],
      ],
    };
    assert.deepEqual(await sent({ prompt }), [
      [{ asked: "q", list: [[1, "A"]] }, ["Is 1 relevant?", undefined]],
      [passages, ["Is 1 relevant?", undefined], ["Is 2 relevant?", undefined]],
      [passages, ["Which one is best?", { c1: "Number 1", c2: "Number 2" }]],
    ]);
  });

  it("can be replaced in part, for one stage", async () => {
    const requests = await sent({
      prompt: { relevant: (candidate) => `Search ${candidate}` },
      levels: [{ prompt: { relevant: (candidate) => `Level ${candidate}` } }],
      rerank: { promote: "first", prompt: { best: () => "Best" } },
    });
    const passages = {
      query: "q",
      candidates: [
        { under: ["A"] },
        { candidate: 1, description: "a.1" },
        { candidate: 2, description: "a.2" },
      ],
    };
    assert.deepEqual(requests, [
      [
        { query: "q", candidates: [{ candidate: 1, description: "A" }] },
        ["Level 1", undefined],
      ],
      [passages, ["Search 1", undefined], ["Search 2", undefined]],
      [passages, ["Best", { c1: { candidate: 1 }, c2: { candidate: 2 } }]],
    ]);
  });

  it("can be replaced for the passages alone", async () => {
    const requests = await sent({
      leaves: { prompt: { relevant: (candidate) => `Leaf ${candidate}` } },
      rerank: false,
    });
    assert.deepEqual(
      requests.map((request) => (request as unknown[]).slice(1)),
      [
        [[{ operation: "is_relevant", candidate: 1, to: "query" }, undefined]],
        [
          ["Leaf 1", undefined],
          ["Leaf 2", undefined],
        ],
      ],
    );
  });
});

describe("an answer to a yes/no question", () => {
  function answering(answers: Readonly<Record<string, Answer>>): DecisionModel {
    return { decide: () => Promise.resolve({ answers }) };
  }

  it("must be there and be a probability", async () => {
    const wrong: [Readonly<Record<string, Answer>>, string][] = [
      [{}, "no answer"],
      [{ c1: { type: "refusal" } }, "a refusal answer"],
      [{ c1: { type: "choice", choice: "c1" } }, "a choice answer"],
      [{ c1: { type: "noul", noul: -0.1 } }, "a noul answer"],
      [{ c1: { type: "noul", noul: 1.1 } }, "a noul answer"],
      [{ c1: { type: "noul", noul: NaN } }, "a noul answer"],
    ];
    for (const [answers, given] of wrong) {
      await assert.rejects(
        searchOf(answering(answers), [leaf("a")]).search(QUERY),
        failure(
          "response",
          `The decision model gave ${given} instead of a probability to question c1`,
        ),
      );
    }
  });

  it("may be 0 or 1", async () => {
    for (const noul of [0, 1]) {
      const model = answering({ c1: { type: "noul", noul } });
      const { hits } = await searchOf(model, [leaf("a")]).search(QUERY);
      assert.deepEqual(hits.map(row), [["a", noul, noul, undefined]]);
    }
  });
});
