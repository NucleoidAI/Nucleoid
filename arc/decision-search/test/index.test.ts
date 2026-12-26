import assert from "node:assert/strict";
import { readdir } from "node:fs/promises";
import { describe, it } from "node:test";
import { defined } from "../src/defined.ts";
import * as api from "../src/index.ts";

describe("the package", () => {
  it("exports its functions, classes and defaults, and nothing else", () => {
    assert.deepEqual(Object.keys(api).toSorted(), [
      "DEFAULT_CONCURRENCY",
      "DEFAULT_DESCRIPTIONS",
      "DEFAULT_ITERATIONS",
      "DEFAULT_KEEP",
      "DEFAULT_RESULTS",
      "DEFAULT_RETRIES",
      "DEFAULT_SEED",
      "DEFAULT_SHORTLIST",
      "DEFAULT_TIMEOUT",
      "DecisionSearch",
      "DecisionSearchError",
      "DecisionsClient",
      "Notepad",
      "OPENROUTER_DECISIONS_URL",
      "SYSTEM_ONE_PATH",
      "Tree",
      "above",
      "cluster",
      "isLeaf",
      "openRouter",
      "structured",
      "systemOne",
      "top",
      "topPerParent",
      "topWithRunnerUpBelow",
    ]);
  });

  it("has the documented defaults", () => {
    assert.equal(api.DEFAULT_KEEP, 10);
    assert.equal(api.DEFAULT_RESULTS, 20);
    assert.equal(api.DEFAULT_SHORTLIST, 20);
    assert.equal(api.DEFAULT_CONCURRENCY, 8);
    assert.equal(api.DEFAULT_RETRIES, 2);
    assert.equal(api.DEFAULT_TIMEOUT, 60_000);
    assert.equal(api.DEFAULT_SEED, 1);
    assert.equal(api.DEFAULT_ITERATIONS, 25);
    assert.equal(api.DEFAULT_DESCRIPTIONS, 8);
  });

  it("is loaded as a whole, so that no source file escapes the coverage", async () => {
    const folder = new URL("../src/", import.meta.url);
    const files = await readdir(folder, { recursive: true });
    const sources = files.filter((file) => file.endsWith(".ts"));
    for (const source of sources) await import(new URL(source, folder).href);
    assert(sources.includes("index.ts"));
  });
});

describe("defined", () => {
  it("returns every value but undefined", () => {
    assert.equal(defined(0), 0);
    assert.equal(defined(null), null);
    assert.throws(() => defined(undefined), {
      name: "TypeError",
      message: "An expected value is missing",
    });
  });
});
