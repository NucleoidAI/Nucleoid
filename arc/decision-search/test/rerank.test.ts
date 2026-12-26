import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { Answer, DecisionModel } from "../src/index.ts";
import {
  described,
  failure,
  leaf,
  numbers,
  outline,
  QUERY,
  row,
  scripted,
  searchOf,
  shown,
} from "./support.ts";

const RELEVANCE = { a: 0.9, b: 0.8, c: 0.7, d: 0.6 };
const PASSAGES = ["a", "b", "c", "d"].map(leaf);

function choosing(best?: Answer): DecisionModel {
  const answering = scripted({ relevance: RELEVANCE });
  return {
    decide: (request) =>
      "best" in request.questions
        ? Promise.resolve({ answers: best === undefined ? {} : { best } })
        : answering.decide(request),
  };
}

describe("rerank", () => {
  it("orders only the shortlist and leaves the rest below it", async () => {
    const shares = { a: 0.2, b: 0.3, c: 0.5 };
    const model = scripted({ relevance: RELEVANCE, shares });
    const search = searchOf(model, PASSAGES, { rerank: { shortlist: 3 } });
    const { hits, stages } = await search.search(QUERY);
    assert.deepEqual(model.requests.map(shown), [
      ["a", "b", "c", "d"],
      ["a", "b", "c"],
    ]);
    assert.deepEqual(hits.map(row), [
      ["c", 0.7, 0.7, 0.5],
      ["b", 0.8, 0.8, 0.3],
      ["a", 0.9, 0.9, 0.2],
      ["d", 0.6, 0.6, undefined],
    ]);
    assert.deepEqual(outline(stages), [
      ["leaves", 1, 4, ["a", "b", "c", "d"]],
      ["rerank", 1, 3, ["c", "b", "a"]],
    ]);
  });

  it("chooses among 20 results when nothing is set", async () => {
    const model = scripted();
    const search = searchOf(model, numbers(25).map(leaf), {
      leaves: { keep: 25 },
    });
    const { hits } = await search.search(QUERY);
    assert.deepEqual(model.requests.map(shown)[1], numbers(20));
    assert.deepEqual(
      hits.map(({ choice }) => choice !== undefined),
      numbers(25).map((number) => Number(number) <= 20),
    );
  });

  it("keeps the earlier order between equal shares", async () => {
    const model = scripted({
      relevance: { a: 0.6, b: 0.7, c: 0.8, d: 0.9 },
      shares: { a: 0.4, b: 0.1, c: 0.4, d: 0.1 },
    });
    const { hits } = await searchOf(model, PASSAGES).search(QUERY);
    assert.deepEqual(described(hits), ["c", "a", "d", "b"]);
  });

  it("may move only the chosen passage to the top", async () => {
    const shares = { a: 0.1, b: 0.2, c: 0.7 };
    const model = scripted({ relevance: RELEVANCE, shares });
    const search = searchOf(model, PASSAGES, { rerank: { promote: "first" } });
    const { hits } = await search.search(QUERY);
    assert.deepEqual(hits.map(row), [
      ["c", 0.7, 0.7, 0.7],
      ["a", 0.9, 0.9, 0.1],
      ["b", 0.8, 0.8, 0.2],
      ["d", 0.6, 0.6, 0],
    ]);
  });

  it("can be turned off", async () => {
    const model = scripted({ relevance: RELEVANCE });
    const search = searchOf(model, PASSAGES, { rerank: false });
    const { hits, stages } = await search.search(QUERY);
    assert.deepEqual(described(hits), ["a", "b", "c", "d"]);
    assert.deepEqual(outline(stages), [["leaves", 1, 4, ["a", "b", "c", "d"]]]);
    assert.equal(model.requests.length, 1);
  });

  it("is left out when there is nothing to choose from", async () => {
    const model = scripted({ relevance: RELEVANCE });
    const search = searchOf(model, PASSAGES, { leaves: { keep: 1 } });
    const { hits, stages } = await search.search(QUERY);
    assert.deepEqual(hits.map(row), [["a", 0.9, 0.9, undefined]]);
    assert.deepEqual(outline(stages), [["leaves", 1, 4, ["a"]]]);
    assert.equal(model.requests.length, 1);
  });

  it("chooses as soon as there are two results", async () => {
    const model = scripted({ relevance: RELEVANCE, shares: { b: 1 } });
    const search = searchOf(model, PASSAGES, { leaves: { keep: 2 } });
    const { hits } = await search.search(QUERY);
    assert.deepEqual(described(hits), ["b", "a"]);
  });

  it("needs probabilities to order, but not to promote", async () => {
    const model = choosing({ type: "choice", choice: "c3" });
    await assert.rejects(
      searchOf(model, PASSAGES).search(QUERY),
      failure(
        "response",
        "The decision model gave no probabilities to order the shortlist by",
      ),
    );
    const search = searchOf(model, PASSAGES, { rerank: { promote: "first" } });
    const { hits } = await search.search(QUERY);
    assert.deepEqual(described(hits), ["c", "a", "b", "d"]);
    assert(hits.every((hit) => !("choice" in hit)));
  });

  it("refuses an answer that is none of the options", async () => {
    const answers: [Answer | undefined, string][] = [
      [undefined, "no answer"],
      [{ type: "choice", choice: "c9" }, "a choice answer"],
      [{ type: "noul", noul: 1 }, "a noul answer"],
      [{ type: "refusal" }, "a refusal answer"],
    ];
    for (const [answer, given] of answers) {
      await assert.rejects(
        searchOf(choosing(answer), PASSAGES).search(QUERY),
        failure(
          "response",
          `The decision model gave ${given} instead of one of the offered options`,
        ),
      );
    }
  });

  it("refuses a share that is missing or no probability", async () => {
    for (const share of [{}, { c4: -0.1 }, { c4: 1.1 }, { c4: NaN }]) {
      const probabilities = { c1: 1, c2: 0, c3: 0, ...share };
      const model = choosing({ type: "choice", choice: "c1", probabilities });
      await assert.rejects(
        searchOf(model, PASSAGES).search(QUERY),
        failure(
          "response",
          "The decision model gave no probability to option c4",
        ),
      );
    }
  });
});
