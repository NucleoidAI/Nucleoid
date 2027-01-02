import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { setTimeout } from "node:timers/promises";
import type { DecisionModel, Json } from "../src/index.ts";
import {
  branch,
  described,
  failure,
  leaf,
  named,
  numbers,
  outline,
  QUERY,
  row,
  scripted,
  searchOf,
  shown,
  type Script,
  type Settings,
} from "./support.ts";

const HELP = [
  branch(
    "Router",
    branch("Wi-Fi", "Set the password", "Set the name"),
    branch("Restart", "Unplug it"),
  ),
  branch("Thermostat", branch("Schedule", "Add a time")),
];

const HELPFUL: Script = {
  relevance: {
    Router: 0.9,
    Thermostat: 0.4,
    "Wi-Fi": 0.8,
    Restart: 0.3,
    "Set the password": 0.6,
    "Set the name": 0.7,
  },
  shares: { "Set the password": 0.9, "Set the name": 0.1 },
};

function falling(description: string): number {
  return 1 - Number(description.split(".").at(-1)) / 1000;
}

describe("a search", () => {
  it("goes down level by level and never shows what it dropped", async () => {
    const model = scripted(HELPFUL);
    const search = searchOf(model, HELP, { levels: [{ keep: 1 }] });
    const { hits, stages, spending } = await search.search(QUERY);

    assert.deepEqual(model.requests.map(shown), [
      ["Router", "Thermostat"],
      ["Wi-Fi", "Restart"],
      ["Set the password", "Set the name"],
      ["Set the password", "Set the name"],
    ]);
    assert.deepEqual(hits.map(row), [
      ["Set the password", 0.6, 0.6, 0.9],
      ["Set the name", 0.7, 0.7, 0.1],
    ]);
    assert.deepEqual(outline(stages), [
      ["level", 1, 2, ["Router"]],
      ["level", 2, 2, ["Wi-Fi"]],
      ["leaves", 3, 2, ["Set the name", "Set the password"]],
      ["rerank", 3, 2, ["Set the password", "Set the name"]],
    ]);
    assert.equal(spending.requests, 4);
  });

  it("starts with the passages when the corpus is a flat list", async () => {
    const model = scripted({
      relevance: { a: 0.2, b: 0.9, c: 0.5 },
      shares: { a: 0.1, b: 0.3, c: 0.6 },
    });
    const search = searchOf(model, ["a", "b", "c"].map(leaf));
    const { hits, stages } = await search.search(QUERY);
    assert.deepEqual(described(hits), ["c", "b", "a"]);
    assert.deepEqual(outline(stages), [
      ["leaves", 1, 3, ["b", "c", "a"]],
      ["rerank", 1, 3, ["c", "b", "a"]],
    ]);
  });

  it("lets a passage near the top wait for the passage stage", async () => {
    const model = scripted({
      relevance: { Contact: 0.9, Router: 0.5, "Set the password": 0.8 },
    });
    const corpus = [leaf("Contact"), branch("Router", "Set the password")];
    const search = searchOf(model, corpus, { rerank: false });
    const { hits, stages } = await search.search(QUERY);
    assert.deepEqual(model.requests.map(shown), [
      ["Router"],
      ["Contact", "Set the password"],
    ]);
    assert.deepEqual(described(hits), ["Contact", "Set the password"]);
    assert.deepEqual(outline(stages), [
      ["level", 1, 1, ["Router"]],
      ["leaves", 2, 2, ["Contact", "Set the password"]],
    ]);
  });

  it("keeps 10 of a level and every passage when nothing is set", async () => {
    const corpus = numbers(12).map((topic) =>
      branch(topic, ...numbers(3, `${topic}.`)),
    );
    const model = scripted({ relevance: falling });
    const { hits, stages } = await searchOf(model, corpus).search(QUERY);
    assert.deepEqual(
      stages.map(({ kind, candidates, kept }) => [
        kind,
        candidates,
        kept.length,
      ]),
      [
        ["level", 12, 10],
        ["leaves", 30, 30],
        ["rerank", 20, 20],
      ],
    );
    assert.deepEqual(described(stages[0]?.kept ?? []), numbers(10));
    assert.equal(hits.length, 30);
  });

  it("uses the last level's settings for all deeper levels", async () => {
    const corpus = numbers(3).map((first) =>
      branch(
        first,
        ...numbers(3, `${first}.`).map((second) =>
          branch(
            second,
            ...numbers(3, `${second}.`).map((third) =>
              branch(third, `${third}.1`),
            ),
          ),
        ),
      ),
    );
    const search = searchOf(scripted({ relevance: falling }), corpus, {
      levels: [{ keep: 2 }, { keep: 1 }],
    });
    const { stages } = await search.search(QUERY);
    assert.deepEqual(outline(stages), [
      ["level", 1, 3, ["1", "2"]],
      ["level", 2, 6, ["1.1"]],
      ["level", 3, 3, ["1.1.1"]],
      ["leaves", 4, 1, ["1.1.1.1"]],
    ]);
  });

  it("breaks ties by the order of the tree", async () => {
    const model = scripted({ relevance: { a: 0.5, b: 0.5, c: 0.6, d: 0.5 } });
    const search = searchOf(model, ["a", "b", "c", "d"].map(leaf));
    const { hits } = await search.search(QUERY);
    assert.deepEqual(described(hits), ["c", "a", "b", "d"]);
  });

  it("finds nothing in an empty corpus, without a request", async () => {
    const model = scripted();
    const { hits, stages, spending } = await searchOf(model, []).search(QUERY);
    assert.deepEqual(hits, []);
    assert.deepEqual(stages, []);
    assert.deepEqual(spending, {
      requests: 0,
      inputTokens: undefined,
      cost: undefined,
    });
    assert.equal(model.requests.length, 0);
  });

  it("never asks about a node whose list of children is empty", async () => {
    const model = scripted({ relevance: { Router: 0.5, Restart: 0.5 } });
    const corpus = [branch("Camera"), branch("Router", "Restart")];
    const { hits } = await searchOf(model, corpus).search(QUERY);
    assert.deepEqual(model.requests.map(shown), [["Router"], ["Restart"]]);
    assert.deepEqual(described(hits), ["Restart"]);
  });

  it("adds up what its stages spent and how long they took", async () => {
    const usage = { inputTokens: 100, cost: 0.25 };
    const answering = scripted({ ...HELPFUL, usage });
    const slow: DecisionModel = {
      decide: async (request, options) => {
        await setTimeout(20);
        return answering.decide(request, options);
      },
    };
    const search = searchOf(slow, HELP);
    const { spending, stages, milliseconds } = await search.search(QUERY);
    assert.deepEqual(spending, { requests: 4, inputTokens: 400, cost: 1 });
    for (const stage of stages) {
      assert.equal(stage.requests, 1);
      assert.equal(stage.inputTokens, 100);
      assert.equal(stage.cost, 0.25);
      assert(stage.milliseconds >= 15);
    }
    const added = stages.reduce((sum, stage) => sum + stage.milliseconds, 0);
    assert(milliseconds >= added);
    assert(milliseconds < added + 1000);
  });

  it("fails with the error of its model", async () => {
    const reason = new Error("No credits left");
    const model: DecisionModel = { decide: () => Promise.reject(reason) };
    await assert.rejects(searchOf(model, HELP).search(QUERY), reason);
  });
});

describe("relevance", () => {
  const relevance = { a: 0.9, b: 0.5, c: 0.49, d: 0.7 };
  const passages = Object.keys(relevance).map(leaf);

  it("brings every passage that reaches it when there is no number", async () => {
    const model = scripted({
      relevance: (description) => (Number(description) > 25 ? 0.49 : 0.5),
    });
    const search = searchOf(model, numbers(30).map(leaf), {
      leaves: { relevance: 0.5 },
    });
    const { hits } = await search.search(QUERY);
    assert.deepEqual(described(hits), numbers(25));
  });

  it("brings that many from the top when there is a number", async () => {
    const found = async (keep: number): Promise<Json[]> => {
      const search = searchOf(scripted({ relevance }), passages, {
        leaves: { relevance: 0.5, keep },
        rerank: false,
      });
      return described((await search.search(QUERY)).hits);
    };
    assert.deepEqual(await found(2), ["a", "d"]);
    assert.deepEqual(await found(4), ["a", "d", "b"]);
  });

  it("leaves the choice to the passages that reach it", async () => {
    const model = scripted({ relevance, shares: { b: 0.8, d: 0.2 } });
    const search = searchOf(model, passages, { leaves: { relevance: 0.5 } });
    const { hits } = await search.search(QUERY);
    assert.deepEqual(model.requests.map(shown), [
      ["a", "b", "c", "d"],
      ["a", "b", "d"],
    ]);
    assert.deepEqual(described(hits), ["b", "d", "a"]);
  });

  it("finds nothing when no passage reaches it", async () => {
    const model = scripted({ relevance });
    const search = searchOf(model, passages, { leaves: { relevance: 0.91 } });
    const { hits, stages } = await search.search(QUERY);
    assert.deepEqual(hits, []);
    assert.deepEqual(outline(stages), [["leaves", 1, 4, []]]);
    assert.equal(model.requests.length, 1);
  });

  it("lets every group go on that reaches it, instead of 10", async () => {
    const corpus = numbers(13).map((topic) => branch(topic, `${topic}.1`));
    for (const [least, reaching] of [
      [0.5, numbers(12)],
      [0, numbers(13)],
    ] as const) {
      const model = scripted({
        relevance: (description) => (description === "13" ? 0.4 : 0.5),
      });
      const search = searchOf(model, corpus, {
        levels: [{ relevance: least }],
      });
      const { stages } = await search.search(QUERY);
      assert.deepEqual(described(stages[0]?.kept ?? []), reaching);
      assert.deepEqual(
        model.requests.map(shown)[1],
        reaching.map((topic) => `${topic}.1`),
      );
    }
  });

  it("counts the score, not the probability, when a passage inherits", async () => {
    const model = scripted({ relevance: { A: 0.6, "a.1": 0.9, "a.2": 0.8 } });
    const search = searchOf(model, [branch("A", "a.1", "a.2")], {
      leaves: { relevance: 0.5, inherit: true },
    });
    const { hits } = await search.search(QUERY);
    assert.deepEqual(hits.map(row), [["a.1", 0.9, 0.9 * 0.6, undefined]]);
  });

  it("comes before a budget that is a function", async () => {
    const seen: Json[][] = [];
    const search = searchOf(scripted({ relevance }), passages, {
      leaves: {
        relevance: 0.5,
        keep: (ranked, tree) => {
          seen.push([...described(ranked), tree.size]);
          return ranked.slice(1);
        },
      },
      rerank: false,
    });
    const { hits } = await search.search(QUERY);
    assert.deepEqual(seen, [["a", "d", "b", 4]]);
    assert.deepEqual(described(hits), ["d", "b"]);
  });

  it("lets an included group through, but no included passage", async () => {
    const model = scripted({
      relevance: { ...HELPFUL.relevance, "Add a time": 0.3, "Unplug it": 0.2 },
    });
    const search = searchOf(model, HELP, {
      levels: [{ relevance: 0.5 }],
      leaves: { relevance: 0.5 },
      rerank: false,
    });
    const { hits, stages } = await search.search(QUERY, {
      include: [named(HELP, "Schedule"), named(HELP, "Unplug it")],
    });
    assert.deepEqual(outline(stages), [
      ["level", 1, 2, ["Router"]],
      ["level", 2, 2, ["Wi-Fi", "Schedule"]],
      ["leaves", 3, 4, ["Set the name", "Set the password"]],
    ]);
    assert.deepEqual(described(hits), ["Set the name", "Set the password"]);
  });
});

describe("inherit", () => {
  it("multiplies a probability by the score of the parent", async () => {
    const model = scripted({
      relevance: { A: 0.5, B: 1, a: 0.75, b: 0.25, "a.1": 1, "b.1": 0.5 },
    });
    const corpus = [
      branch("A", branch("a", "a.1")),
      branch("B", branch("b", "b.1")),
    ];
    const search = searchOf(model, corpus, {
      levels: [{ inherit: true }],
      leaves: { inherit: true },
      rerank: false,
    });
    const { hits, stages } = await search.search(QUERY);
    assert.deepEqual(
      stages.map(({ kept }) => kept.map(row)),
      [
        [
          ["B", 1, 1, undefined],
          ["A", 0.5, 0.5, undefined],
        ],
        [
          ["a", 0.75, 0.375, undefined],
          ["b", 0.25, 0.25, undefined],
        ],
        [
          ["a.1", 1, 0.375, undefined],
          ["b.1", 0.5, 0.125, undefined],
        ],
      ],
    );
    assert.deepEqual(described(hits), ["a.1", "b.1"]);
  });

  it("is off when it is not set", async () => {
    const { hits, stages } = await searchOf(scripted(HELPFUL), HELP).search(
      QUERY,
    );
    const judged = [...hits, ...stages.flatMap(({ kept }) => kept)];
    assert(judged.every(({ probability, score }) => probability === score));
  });
});

describe("include", () => {
  const relevance = { Router: 0.9, "Wi-Fi": 0.8, "Set the password": 0.7 };
  const settings: Settings = { levels: [{ keep: 1 }], rerank: false };
  const inheriting: Settings = { ...settings, leaves: { inherit: true } };

  it("adds a passage that the search would not have reached", async () => {
    const model = scripted({ relevance: { ...relevance, "Add a time": 0.95 } });
    const search = searchOf(model, HELP, settings);
    const { hits } = await search.search(QUERY, {
      include: [named(HELP, "Add a time"), named(HELP, "Set the password")],
    });
    assert.deepEqual(model.requests.map(shown)[2], [
      "Set the password",
      "Set the name",
      "Add a time",
    ]);
    assert.deepEqual(described(hits), [
      "Add a time",
      "Set the password",
      "Set the name",
    ]);
  });

  it("keeps a dropped group, with the score that it got", async () => {
    const model = scripted({ relevance: { ...relevance, Thermostat: 0.4 } });
    const search = searchOf(model, HELP, settings);
    const { stages } = await search.search(QUERY, {
      include: [named(HELP, "Thermostat"), named(HELP, "Router")],
    });
    assert.deepEqual(stages[0]?.kept.map(row), [
      ["Router", 0.9, 0.9, undefined],
      ["Thermostat", 0.4, 0.4, undefined],
    ]);
    assert.deepEqual(outline(stages), [
      ["level", 1, 2, ["Router", "Thermostat"]],
      ["level", 2, 3, ["Wi-Fi"]],
      ["leaves", 3, 2, ["Set the password", "Set the name"]],
    ]);
  });

  it("gives a group that the model never saw a score of 1", async () => {
    const model = scripted({ relevance: { ...relevance, "Add a time": 0.5 } });
    const search = searchOf(model, HELP, inheriting);
    const { hits, stages } = await search.search(QUERY, {
      include: [named(HELP, "Schedule"), named(HELP, "Restart")],
    });
    assert.deepEqual(stages[1]?.kept.map(row), [
      ["Wi-Fi", 0.8, 0.8, undefined],
      ["Schedule", 1, 1, undefined],
      ["Restart", 0, 0, undefined],
    ]);
    assert.deepEqual(hits.map(row), [
      ["Set the password", 0.7, 0.7 * 0.8, undefined],
      ["Add a time", 0.5, 0.5, undefined],
      ["Set the name", 0, 0, undefined],
      ["Unplug it", 0, 0, undefined],
    ]);
  });

  it("does not lower a passage whose parent has no score", async () => {
    const model = scripted({ relevance: { ...relevance, "Add a time": 0.6 } });
    const search = searchOf(model, HELP, inheriting);
    const { hits } = await search.search(QUERY, {
      include: [named(HELP, "Add a time")],
    });
    assert.deepEqual(hits.map(row), [
      ["Add a time", 0.6, 0.6, undefined],
      ["Set the password", 0.7, 0.7 * 0.8, undefined],
      ["Set the name", 0, 0, undefined],
    ]);
  });

  it("does not last until the next search", async () => {
    const search = searchOf(scripted({ relevance }), HELP, settings);
    const include = [named(HELP, "Add a time"), named(HELP, "Schedule")];
    const first = await search.search(QUERY, { include });
    const second = await search.search(QUERY);
    assert.equal(first.hits.length, 3);
    assert.deepEqual(described(second.hits), [
      "Set the password",
      "Set the name",
    ]);
  });

  it("refuses a node of another tree", async () => {
    await assert.rejects(
      searchOf(scripted(), HELP).search(QUERY, { include: [leaf("Foreign")] }),
      failure("configuration", "A node is not part of the tree"),
    );
  });
});

describe("a budget that is a function", () => {
  it("sees the ranking and the tree, and decides what goes on", async () => {
    const corpus = [branch("A", "a.1"), branch("B", "b.1"), branch("C", "c.1")];
    const model = scripted({ relevance: { A: 0.1, B: 0.3, C: 0.2 } });
    const seen: unknown[] = [];
    const search = searchOf(model, corpus, {
      levels: [
        {
          keep: (ranked, tree) => {
            seen.push([described(ranked), tree.size]);
            return ranked.slice(1);
          },
        },
        {},
      ],
      leaves: {
        keep: (ranked, tree) => {
          seen.push([described(ranked), tree.size]);
          return ranked.toReversed();
        },
      },
      rerank: false,
    });
    const { hits } = await search.search(QUERY);
    assert.deepEqual(seen, [
      [["B", "C", "A"], 6],
      [["a.1", "c.1"], 6],
    ]);
    assert.deepEqual(described(hits), ["c.1", "a.1"]);
  });

  it("finds nothing under a passage that it keeps on a level", async () => {
    const passage = leaf("Contact");
    const corpus = [passage, branch("Router", "Restart")];
    const search = searchOf(scripted(), corpus, {
      levels: [{ keep: () => [{ node: passage, probability: 1, score: 1 }] }],
    });
    const { hits } = await search.search(QUERY);
    assert.deepEqual(described(hits), ["Contact"]);
  });
});

describe("expand", () => {
  it("chooses the children that go on, by the rank of the parent", async () => {
    const corpus = [
      branch("A", ...numbers(3, "a.")),
      branch("B", ...numbers(3, "b.")),
    ];
    const model = scripted({ relevance: { A: 0.5, B: 0.9 } });
    const seen: unknown[] = [];
    const search = searchOf(model, corpus, {
      levels: [
        {
          expand: (kept, rank) => {
            seen.push([rank, ...row(kept)]);
            return (kept.node.children ?? []).slice(0, 2 - rank);
          },
        },
      ],
      rerank: false,
    });
    await search.search(QUERY);
    assert.deepEqual(seen, [
      [0, "B", 0.9, 0.9, undefined],
      [1, "A", 0.5, 0.5, undefined],
    ]);
    assert.deepEqual(model.requests.map(shown)[1], ["a.1", "b.1", "b.2"]);
  });

  it("may stop at every kept node", async () => {
    const model = scripted(HELPFUL);
    const search = searchOf(model, HELP, { levels: [{ expand: () => [] }] });
    const { hits, stages } = await search.search(QUERY);
    assert.deepEqual(hits, []);
    assert.deepEqual(outline(stages), [
      ["level", 1, 2, ["Router", "Thermostat"]],
    ]);
    assert.equal(model.requests.length, 1);
  });

  it("may only return children of the kept node", async () => {
    const router = named(HELP, "Router");
    const foreign = named(HELP, "Add a time");
    const wrong: Settings["levels"] = [
      { expand: () => router.children ?? [] },
      { expand: ({ node }) => [...(node.children ?? []), foreign] },
    ];
    for (const level of wrong) {
      await assert.rejects(
        searchOf(scripted(HELPFUL), HELP, { levels: [level] }).search(QUERY),
        failure(
          "configuration",
          "A level's expand must return children of the kept node",
        ),
      );
    }
  });
});

describe("the settings of a search", () => {
  it("are checked before the first request", () => {
    const wrong: [Settings, string][] = [
      [{ levels: [{ keep: 0 }] }, "A budget must be a positive integer"],
      [{ leaves: { keep: 1.5 } }, "A budget must be a positive integer"],
      [
        { leaves: { relevance: 0.5, keep: 0 } },
        "A budget must be a positive integer",
      ],
      [
        { levels: [{ relevance: -0.01 }] },
        "A relevance must be a probability between 0 and 1",
      ],
      [
        { leaves: { relevance: 50 } },
        "A relevance must be a probability between 0 and 1",
      ],
      [
        { leaves: { relevance: NaN } },
        "A relevance must be a probability between 0 and 1",
      ],
      [
        { levels: [{ request: { candidates: 0 } }] },
        "A request's candidates must be a positive integer",
      ],
      [
        { leaves: { request: { size: 0 } } },
        "A request's size must be positive",
      ],
      [
        { leaves: { request: { size: NaN } } },
        "A request's size must be positive",
      ],
      [
        { levels: [{ rescore: 0 }] },
        "A rescore count must be a positive integer",
      ],
      [{ rerank: { shortlist: 0 } }, "A shortlist must be a positive integer"],
      [{ concurrency: 0 }, "The concurrency must be a positive integer"],
    ];
    for (const [settings, message] of wrong) {
      assert.throws(
        () => searchOf(scripted(), HELP, settings),
        failure("configuration", message),
      );
    }
  });
});
