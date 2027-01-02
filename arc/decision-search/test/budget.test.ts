import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { everything, keeper } from "../src/budget.ts";
import {
  above,
  top,
  topPerParent,
  topWithRunnerUpBelow,
  Tree,
  type Json,
  type Keep,
} from "../src/index.ts";
import { branch, described, failure, leaf, named } from "./support.ts";

const roots = [
  branch("Router", "r1", "r2", "r3"),
  branch("Camera", "c1", "c2"),
  leaf("Contact"),
  leaf("Imprint"),
];
const tree = new Tree<unknown>(roots);

function kept(
  keep: Keep,
  ranking: readonly (readonly [string, number])[],
): Json[] {
  const ranked = ranking.map(([description, score]) => ({
    node: named(roots, description),
    probability: score,
    score,
  }));
  return described(keep(ranked, tree));
}

describe("top", () => {
  it("keeps the first ones, or all when there are fewer", () => {
    const ranking = [
      ["r1", 0.9],
      ["c1", 0.5],
      ["r2", 0.1],
    ] as const;
    assert.deepEqual(kept(top(2), ranking), ["r1", "c1"]);
    assert.deepEqual(kept(top(9), ranking), ["r1", "c1", "r2"]);
  });
});

describe("topPerParent", () => {
  it("keeps the first ones under each parent, in their order", () => {
    const ranking = [
      ["r3", 0.9],
      ["c2", 0.8],
      ["r1", 0.7],
      ["r2", 0.6],
      ["c1", 0.5],
    ] as const;
    assert.deepEqual(kept(topPerParent(1), ranking), ["r3", "c2"]);
    assert.deepEqual(kept(topPerParent(2), ranking), ["r3", "c2", "r1", "c1"]);
  });

  it("treats the top-level nodes as children of one parent", () => {
    const ranking = [
      ["Imprint", 0.9],
      ["r1", 0.8],
      ["Contact", 0.7],
    ] as const;
    assert.deepEqual(kept(topPerParent(1), ranking), ["Imprint", "r1"]);
  });
});

describe("above", () => {
  it("keeps every score of at least the threshold, which may be none", () => {
    const ranking = [
      ["r1", 0.9],
      ["r2", 0.5],
      ["r3", 0.49],
    ] as const;
    assert.deepEqual(kept(above(0.5), ranking), ["r1", "r2"]);
    assert.deepEqual(kept(above(0), ranking), ["r1", "r2", "r3"]);
    assert.deepEqual(kept(above(1), ranking), []);
  });
});

describe("topWithRunnerUpBelow", () => {
  it("keeps only the best one when its score reaches the threshold", () => {
    const ranking = [
      ["r1", 0.8],
      ["r2", 0.7],
      ["r3", 0.6],
    ] as const;
    assert.deepEqual(kept(topWithRunnerUpBelow(0.8), ranking), ["r1"]);
    assert.deepEqual(kept(topWithRunnerUpBelow(0.81), ranking), ["r1", "r2"]);
  });

  it("keeps nothing of nothing", () => {
    assert.deepEqual(kept(topWithRunnerUpBelow(0.8), []), []);
  });
});

describe("a budget", () => {
  it("is a number or a function", () => {
    const ranking = [
      ["r1", 0.9],
      ["r2", 0.5],
    ] as const;
    const last: Keep = (ranked) => ranked.slice(-1);
    for (const [budget, first] of [
      [1, "r1"],
      [last, "r2"],
    ] as const) {
      assert.deepEqual(kept(keeper({ keep: budget }, 2), ranking), [first]);
      assert.deepEqual(kept(keeper({}, budget), ranking), [first]);
    }
  });

  it("must be a positive integer", () => {
    const refused = failure(
      "configuration",
      "A budget must be a positive integer",
    );
    for (const count of [0, -1, 1.5, NaN, Infinity]) {
      assert.throws(() => top(count), refused);
      assert.throws(() => topPerParent(count), refused);
      assert.throws(() => keeper({ keep: count }, everything), refused);
    }
  });

  it("takes only a probability as a threshold", () => {
    const refused = failure(
      "configuration",
      "A threshold must be a probability between 0 and 1",
    );
    for (const threshold of [-0.01, 1.01, NaN]) {
      assert.throws(() => above(threshold), refused);
      assert.throws(() => topWithRunnerUpBelow(threshold), refused);
    }
  });
});
