import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { isLeaf, Tree } from "../src/index.ts";
import { branch, failure, leaf } from "./support.ts";

const password = leaf("Set the password");
const name = leaf("Set the name");
const wifi = branch("Wi-Fi", password, name);
const lights = leaf("What the lights mean");
const router = branch("Router", wifi, lights);
const empty = branch("Camera");
const tree = new Tree([router, empty]);

describe("a tree", () => {
  it("knows its size, its height and its top-level nodes", () => {
    assert.equal(tree.size, 6);
    assert.equal(tree.height, 3);
    assert.deepEqual(tree.roots, [router, empty]);
  });

  it("numbers its nodes from top to bottom, each before its children", () => {
    const nodes = [router, wifi, password, name, lights, empty];
    assert.deepEqual(
      nodes.map((node) => tree.order(node)),
      [0, 1, 2, 3, 4, 5],
    );
  });

  it("knows the parent, the depth and the ancestors of a node", () => {
    assert.equal(tree.parent(router), undefined);
    assert.equal(tree.parent(name), wifi);
    assert.equal(tree.depth(router), 1);
    assert.equal(tree.depth(lights), 2);
    assert.equal(tree.depth(name), 3);
    assert.deepEqual(tree.ancestors(router), []);
    assert.deepEqual(tree.ancestors(name), [router, wifi]);
  });

  it("lists nodes in its own order, each once", () => {
    assert.deepEqual(tree.inOrder([empty, name, router, name, password]), [
      router,
      password,
      name,
      empty,
    ]);
  });

  it("compares nodes by identity", () => {
    assert.equal(tree.has(name), true);
    assert.equal(tree.has(leaf("Set the name")), false);
  });

  it("may be empty", () => {
    const nothing = new Tree([]);
    assert.equal(nothing.size, 0);
    assert.equal(nothing.height, 0);
  });

  it("refuses a node that appears twice", () => {
    const twice = failure(
      "configuration",
      "A node appears more than once in the tree",
    );
    assert.throws(() => new Tree([name, name]), twice);
    assert.throws(() => new Tree([wifi, name]), twice);
  });

  it("refuses to place a node of another tree", () => {
    const foreign = leaf("Set the name");
    const elsewhere = failure(
      "configuration",
      "A node is not part of the tree",
    );
    assert.throws(() => tree.parent(foreign), elsewhere);
    assert.throws(() => tree.depth(foreign), elsewhere);
    assert.throws(() => tree.order(foreign), elsewhere);
    assert.throws(() => tree.ancestors(foreign), elsewhere);
    assert.throws(() => tree.inOrder([name, foreign]), elsewhere);
  });

  it("goes as deep as the corpus without running out of stack", () => {
    let chain = leaf("bottom");
    for (let depth = 1; depth < 50_000; depth++) chain = branch("step", chain);
    assert.equal(new Tree([chain]).height, 50_000);
  });
});

describe("a leaf", () => {
  it("is a node without a list of children, even an empty one", () => {
    assert.equal(isLeaf(name), true);
    assert.equal(isLeaf(wifi), false);
    assert.equal(isLeaf(empty), false);
  });
});
