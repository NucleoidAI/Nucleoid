import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { setImmediate } from "node:timers/promises";
import {
  cluster,
  DEFAULT_DESCRIPTIONS,
  DEFAULT_SEED,
  isLeaf,
  Tree,
  type ClusterSettings,
  type Json,
  type Node,
} from "../src/index.ts";
import { failure, leaf, randomBetween } from "./support.ts";

type Settings = Partial<ClusterSettings<string>>;
type Shape = Json | readonly Shape[];

const NESTED = [0, 1000, 20, 1, 1001, 21, 1020, 1021];

function grouped(
  values: readonly number[],
  settings: Settings = {},
): Promise<Node<string>[]> {
  return cluster({
    nodes: values.map((value) => leaf(String(value))),
    vectors: values.map((value) => [value]),
    groups: 2,
    describe: (members) => members.map(({ description }) => description),
    ...settings,
  });
}

function shape(nodes: readonly Node[]): Shape[] {
  return nodes
    .map(({ description, children }): Shape =>
      children === undefined ? description : shape(children),
    )
    .toSorted();
}

function groupsIn(nodes: readonly Node[]): (readonly Node[])[] {
  return nodes.flatMap(({ children }) =>
    children === undefined ? [] : [children, ...groupsIn(children)],
  );
}

describe("cluster", () => {
  it("puts nodes with near vectors into one group", async () => {
    const groups = await cluster({
      nodes: ["a", "b", "c", "d"].map(leaf),
      vectors: [
        [0, 10],
        [9, 0],
        [1, 10],
        [9, 1],
      ],
      groups: 2,
      describe: () => "A group",
    });
    assert.deepEqual(shape(groups), [
      ["a", "c"],
      ["b", "d"],
    ]);
  });

  it("finds groups that lie far apart, whatever the seed", async () => {
    const places = Array.from({ length: 8 }, (_, index) => index * 1e6);
    const steps = [0, 1, 2, 3];
    const values = steps.flatMap((step) => places.map((place) => place + step));
    const expected = places
      .map((place) => steps.map((step) => String(place + step)))
      .toSorted();
    for (let seed = 0; seed < 100; seed++) {
      const groups = await grouped(values, { groups: places.length, seed });
      assert.deepEqual(shape(groups), expected);
    }
  });

  it("describes a group by its members, the most typical first", async () => {
    const groups = await grouped([0, 100, 4, 5, 104, 107]);
    const members = groups.map(({ description, children = [] }) => ({
      description,
      children: children.map((child) => child.description),
    }));
    assert.deepEqual(
      new Set(members),
      new Set([
        { description: ["4", "5", "0"], children: ["0", "4", "5"] },
        { description: ["104", "107", "100"], children: ["100", "104", "107"] },
      ]),
    );
  });

  it("splits groups again that are larger than a size", async () => {
    assert.deepEqual(shape(await grouped(NESTED, { size: 2 })), [
      [
        ["0", "1"],
        ["20", "21"],
      ],
      [
        ["1000", "1001"],
        ["1020", "1021"],
      ],
    ]);
  });

  it("describes a group of groups by the descriptions of those", async () => {
    let written = 0;
    const seen: Json[][] = [];
    const groups = await grouped(NESTED, {
      size: 2,
      describe: (members) => {
        seen.push(members.map(({ description }) => description));
        written += 1;
        return written;
      },
    });
    const inner = groups.map(({ children = [] }) =>
      children.map(({ description }) => description),
    );
    assert.deepEqual(new Set(inner.flat()), new Set([1, 2, 3, 4]));
    assert.deepEqual(new Set(seen.slice(4)), new Set(inner));
  });

  it("makes no group when all nodes would fit into one", async () => {
    const groups = await grouped([1, 2, 3], { size: 3 });
    assert.deepEqual(shape(groups), ["1", "2", "3"]);
  });

  it("makes no more groups than there are nodes", async () => {
    const groups = await grouped([1, 50], { groups: 9 });
    assert.deepEqual(shape(groups), [["1"], ["50"]]);
  });

  it("makes no more groups than their size needs", async () => {
    const groups = await grouped([1, 50, 2, 51], { groups: 4, size: 2 });
    assert.deepEqual(shape(groups), [
      ["1", "2"],
      ["50", "51"],
    ]);
  });

  it("cuts nodes with equal vectors into even groups", async () => {
    const groups = await grouped([7, 7, 7, 7, 7]);
    assert.deepEqual(
      groups.map(({ children }) => children?.length),
      [3, 2],
    );
  });

  it("leaves out a group that lost all its members", async () => {
    const groups = await grouped([0, 1, 9, 1, 5, 6], { groups: 3 });
    assert.deepEqual(shape(groups), [
      ["0", "1", "1"],
      ["5", "6", "9"],
    ]);
  });

  it("does not split off one node after another without end", async () => {
    const values = Array.from({ length: 100 }, (_, power) => 3 ** power);
    const groups = await grouped(values, { size: 2 });
    const { height, size } = new Tree(groups);
    assert.equal(size, 100 + groupsIn(groups).length);
    assert(height < 50, `The tree is ${height} levels high`);
  });

  it("loses no node when distances are too large for a number", async () => {
    const groups = await grouped([0, 1e200, 1, 2e200]);
    assert.deepEqual(shape(groups).flat().toSorted(), [
      "0",
      "1",
      "1e+200",
      "2e+200",
    ]);
  });

  it("still separates nodes at such a distance", async () => {
    const values = [0, 1e200, -1e200, 1, 1e200, -1e200];
    assert.deepEqual(shape(await grouped(values, { groups: 3 })), [
      ["-1e+200", "-1e+200"],
      ["0", "1"],
      ["1e+200", "1e+200"],
    ]);
  });

  it("stops after the given number of rounds", async () => {
    const values = [25, 21, 10, 29, 14, 8];
    assert.deepEqual(shape(await grouped(values, { iterations: 1 })), [
      ["10", "14", "21", "8"],
      ["25", "29"],
    ]);
    assert.deepEqual(shape(await grouped(values)), [
      ["10", "14", "8"],
      ["21", "25", "29"],
    ]);
  });

  it("repeats itself, unless the seed is another", async () => {
    const values = [3, 20, 4, 0, 5, 9, 31, 12, 26, 15];
    const made = async (settings: Settings = {}): Promise<string> =>
      JSON.stringify(await grouped(values, { groups: 3, ...settings }));
    const usual = await made();
    assert.equal(await made(), usual);
    assert.equal(await made({ seed: DEFAULT_SEED }), usual);
    const others = await Promise.all(
      [2, 3, 4, 5, 6].map((seed) => made({ seed })),
    );
    assert(others.some((other) => other !== usual));
  });

  it("keeps every node once and no group larger than allowed", async () => {
    const between = randomBetween(7);
    for (let trial = 0; trial < 300; trial++) {
      const nodes = Array.from({ length: between(1, 40) }, () => leaf("node"));
      const vectors = nodes.map(() => [between(0, 15)]);
      const size = between(2, 6);
      const groups = between(2, 6);
      const made = await grouped([], {
        nodes,
        vectors,
        size,
        groups,
        seed: trial,
      });
      const tree = new Tree(made);
      const inner = groupsIn(made);
      assert(nodes.every((node) => tree.has(node)));
      assert.equal(tree.size, nodes.length + inner.length);
      for (const members of [made, ...inner]) {
        assert(members.length > 0);
        assert(members.length <= (members.every(isLeaf) ? size : groups));
      }
    }
  });

  it("writes only so many descriptions at the same time", async () => {
    const mostAtOnce = async (settings: Settings): Promise<number> => {
      let active = 0;
      let most = 0;
      await grouped(
        Array.from({ length: 24 }, (_, index) => index * 10),
        {
          groups: 12,
          describe: async () => {
            active += 1;
            most = Math.max(most, active);
            await setImmediate();
            active -= 1;
            return "A group";
          },
          ...settings,
        },
      );
      return most;
    };
    assert.equal(await mostAtOnce({ concurrency: 2 }), 2);
    assert.equal(await mostAtOnce({}), DEFAULT_DESCRIPTIONS);
  });

  it("fails when a description fails", async () => {
    const reason = new Error("The language model is busy");
    await assert.rejects(
      grouped([1, 2, 80], { describe: () => Promise.reject(reason) }),
      reason,
    );
  });

  it("takes typed arrays as vectors", async () => {
    const values = [1, 80, 2];
    const groups = await grouped(values, {
      vectors: values.map((value) => Float32Array.of(value, 0)),
    });
    assert.deepEqual(shape(groups), [["1", "2"], ["80"]]);
  });

  it("needs a vector of finite numbers for each node", async () => {
    const wrong: number[][][] = [
      [],
      [[1], [2]],
      [[1], [2], [3], [4]],
      [[1], [2], [3, 3]],
      [[], [], []],
      [[1], [2], [NaN]],
      [[1], [Infinity], [2]],
      [
        [1, 1],
        [2, NaN],
        [3, 3],
      ],
    ];
    const refused = failure(
      "configuration",
      "Clustering needs one vector of finite numbers for each node, all of one length",
    );
    for (const vectors of wrong) {
      await assert.rejects(grouped([1, 2, 3], { vectors }), refused);
    }
    await assert.rejects(grouped([]), refused);
  });

  it("checks its other settings", async () => {
    const wrong: [Settings, string][] = [
      [{ groups: 1 }, "The number of groups must be 2 or more"],
      [{ groups: 2.5 }, "The number of groups must be a positive integer"],
      [{ size: 1 }, "A group's size must be 2 or more"],
      [{ size: 0 }, "A group's size must be a positive integer"],
      [{ iterations: 0 }, "The iterations must be a positive integer"],
      [{ concurrency: 0 }, "The concurrency must be a positive integer"],
    ];
    for (const [settings, message] of wrong) {
      await assert.rejects(
        grouped([1, 2, 3], settings),
        failure("configuration", message),
      );
    }
  });
});
