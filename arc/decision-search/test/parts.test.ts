import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { setImmediate } from "node:timers/promises";
import { positiveInteger } from "../src/errors.ts";
import { DecisionSearchError, Notepad, structured } from "../src/index.ts";
import { limiter } from "../src/limiter.ts";
import { combine, NOTHING, spent } from "../src/spending.ts";
import { failure, leaf } from "./support.ts";

describe("a DecisionSearchError", () => {
  it("carries its code, the HTTP status and the cause", () => {
    const cause = new Error("refused");
    const error = new DecisionSearchError("request", "Not reached", {
      status: 503,
      cause,
    });
    assert(error instanceof Error);
    assert.equal(error.name, "DecisionSearchError");
    assert.equal(error.code, "request");
    assert.equal(error.message, "Not reached");
    assert.equal(error.status, 503);
    assert.equal(error.cause, cause);
  });

  it("needs neither a status nor a cause", () => {
    const error = new DecisionSearchError("response", "No answer");
    assert.equal(error.status, undefined);
    assert.equal(error.cause, undefined);
  });
});

describe("positiveInteger", () => {
  it("returns a positive integer and refuses everything else", () => {
    assert.equal(positiveInteger(1, "A count"), 1);
    assert.equal(positiveInteger(40, "A count"), 40);
    for (const value of [0, -1, 1.5, NaN, Infinity]) {
      assert.throws(
        () => positiveInteger(value, "A count"),
        failure("configuration", "A count must be a positive integer"),
      );
    }
  });
});

describe("a limiter", () => {
  it("runs tasks in turn, never more at once than allowed", async () => {
    const run = limiter(2);
    const started: number[] = [];
    let active = 0;
    let most = 0;
    const results = await Promise.all(
      [1, 2, 3, 4, 5].map((id) =>
        run(async () => {
          started.push(id);
          active += 1;
          most = Math.max(most, active);
          await setImmediate();
          active -= 1;
          return id * 10;
        }),
      ),
    );
    assert.deepEqual(results, [10, 20, 30, 40, 50]);
    assert.deepEqual(started, [1, 2, 3, 4, 5]);
    assert.equal(most, 2);
  });

  it("gives the place of a failed task to the next one", async () => {
    const run = limiter(1);
    const failed = run(() => Promise.reject(new Error("broken")));
    const next = run(() => Promise.resolve("done"));
    await assert.rejects(failed, { message: "broken" });
    assert.equal(await next, "done");
    assert.equal(await run(() => Promise.resolve("later")), "later");
  });
});

describe("a notepad", () => {
  it("lists what was noted, the latest first and each once", () => {
    const [first, second, third] = [leaf("1"), leaf("2"), leaf("3")];
    const notepad = new Notepad<string>();
    assert.equal(notepad.latest, undefined);
    assert.deepEqual(notepad.recent(5), []);

    for (const node of [first, second, third, first]) notepad.note(node);
    assert.equal(notepad.latest, first);
    assert.deepEqual(notepad.recent(5), [first, third, second]);
    assert.deepEqual(notepad.recent(2), [first, third]);
  });

  it("can be cleared", () => {
    const notepad = new Notepad<string>();
    notepad.note(leaf("1"));
    notepad.clear();
    assert.equal(notepad.latest, undefined);
    assert.deepEqual(notepad.recent(5), []);
  });
});

describe("the structured prompt", () => {
  const candidates = [{ number: 1, description: "Router" }];

  it("lists the candidates below a line that names their ancestors", () => {
    assert.deepEqual(
      structured.context("Which one?", [
        { path: ["Router", "Wi-Fi"], candidates },
        { path: [], candidates: [{ number: 2, description: { id: 7 } }] },
      ]),
      {
        query: "Which one?",
        candidates: [
          { under: ["Router", "Wi-Fi"] },
          { candidate: 1, description: "Router" },
          { under: [] },
          { candidate: 2, description: { id: 7 } },
        ],
      },
    );
  });

  it("leaves that line out when all candidates are at the top", () => {
    assert.deepEqual(structured.context("Which?", [{ path: [], candidates }]), {
      query: "Which?",
      candidates: [{ candidate: 1, description: "Router" }],
    });
    assert.deepEqual(
      structured.context("Which?", [{ path: ["Help"], candidates }]),
      {
        query: "Which?",
        candidates: [
          { under: ["Help"] },
          { candidate: 1, description: "Router" },
        ],
      },
    );
  });

  it("has a context without candidates too", () => {
    assert.deepEqual(structured.context("Which?", []), {
      query: "Which?",
      candidates: [],
    });
  });

  it("asks its questions as JSON", () => {
    assert.deepEqual(structured.relevant(3), {
      operation: "is_relevant",
      candidate: 3,
      to: "query",
    });
    assert.deepEqual(structured.best(), {
      operation: "select_most_relevant",
      from: "candidates",
      to: "query",
    });
    assert.deepEqual(structured.option(3), { candidate: 3 });
  });
});

describe("spending", () => {
  it("counts one request with what the model reports", () => {
    assert.deepEqual(spent({ inputTokens: 211, cost: 0.5 }), {
      requests: 1,
      inputTokens: 211,
      cost: 0.5,
    });
    assert.deepEqual(spent(undefined), {
      requests: 1,
      inputTokens: undefined,
      cost: undefined,
    });
  });

  it("adds up what is known", () => {
    assert.deepEqual(
      combine([
        spent({ inputTokens: 100 }),
        spent({ cost: 0.25 }),
        spent({ inputTokens: 11, cost: 0.5 }),
        spent({}),
      ]),
      { requests: 4, inputTokens: 111, cost: 0.75 },
    );
    assert.deepEqual(combine([]), NOTHING);
  });
});
