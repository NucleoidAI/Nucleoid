import assert from "node:assert/strict";
import { getEventListeners } from "node:events";
import { describe, it, type TestContext } from "node:test";
import {
  DecisionsClient,
  OPENROUTER_DECISIONS_URL,
  openRouter,
  systemOne,
  type ClientSettings,
  type DecisionRequest,
} from "../src/index.ts";
import { causeOf, failure, serve, turns, until } from "./support.ts";

const REQUEST: DecisionRequest = {
  state: { query: "Which one?", candidates: [] },
  questions: { c1: { type: "noul", instructions: "Is it relevant?" } },
};
const ANSWERS = { c1: { type: "noul", noul: 0.9 } } as const;

interface Sent {
  readonly url: string;
  readonly headers: Headers;
}

interface Recorder {
  readonly fetch: typeof fetch;
  readonly sent: readonly Sent[];
}

function recorder(answer: (count: number) => Response): Recorder {
  const sent: Sent[] = [];
  return {
    sent,
    fetch: (input, init) => {
      const { url, headers } = new Request(input, init);
      sent.push({ url, headers });
      return new Promise((resolve) => {
        resolve(answer(sent.length));
      });
    },
  };
}

function client(settings: Partial<ClientSettings>): DecisionsClient {
  return new DecisionsClient({
    url: "http://localhost/decisions",
    model: "tiny",
    ...settings,
  });
}

function busy(headers: Record<string, string> = {}): Response {
  return new Response("busy", { status: 503, headers });
}

function asking(seconds: string): () => Response {
  return () => busy({ "retry-after": seconds });
}

function unreachable(): Response {
  throw new TypeError("fetch failed");
}

function listeners(signal: AbortSignal): number {
  return getEventListeners(signal, "abort").length;
}

describe("a request", () => {
  it("is posted as JSON, and its answers and usage are read", async (context) => {
    const { url, received } = await serve(context, () => ({
      body: {
        answers: ANSWERS,
        usage: { input_tokens: 211, output_tokens: 0, cost: 0.5 },
      },
    }));
    const model = client({ url: `${url}/decisions` });

    assert.deepEqual(await model.decide(REQUEST), {
      answers: ANSWERS,
      usage: { inputTokens: 211, cost: 0.5 },
    });
    assert.equal(received.length, 1);
    const [request] = received;
    assert.equal(request?.method, "POST");
    assert.equal(request.url, "/decisions");
    assert.equal(request.headers["content-type"], "application/json");
    assert.equal(request.headers.authorization, undefined);
    assert.deepEqual(request.body, { model: "tiny", ...REQUEST });
  });

  it("carries the key and extra headers and fields", async (context) => {
    const { url, received } = await serve(context, () => ({
      body: { answers: ANSWERS },
    }));
    const model = client({
      url,
      apiKey: "secret",
      headers: { "x-title": "Tests" },
      body: { provider: { order: ["first"] }, model: "another", state: null },
    });

    await model.decide(REQUEST);
    const [request] = received;
    assert.equal(request?.headers.authorization, "Bearer secret");
    assert.equal(request.headers["x-title"], "Tests");
    assert.deepEqual(request.body, {
      provider: { order: ["first"] },
      model: "tiny",
      ...REQUEST,
    });
  });

  it("may bring back every kind of answer", async () => {
    const answers = {
      a: { type: "noul", noul: 0 },
      b: { type: "choice", choice: "c2" },
      c: { type: "choice", choice: "c1", probabilities: { c1: 0.7, c2: 0.3 } },
      d: { type: "refusal" },
    } as const;
    const { fetch } = recorder(() => Response.json({ answers }));
    const { answers: read } = await client({ fetch }).decide(REQUEST);
    assert.deepEqual(read, answers);
  });

  it("reports only the usage that the model knows", async () => {
    const usages = [
      [undefined, {}],
      [{}, {}],
      [{ input_tokens: 0 }, { inputTokens: 0 }],
      [{ cost: 0 }, { cost: 0 }],
      [{ input_tokens: 7, cost: null }, { inputTokens: 7 }],
    ] as const;
    for (const [usage, read] of usages) {
      const { fetch } = recorder(() =>
        Response.json({ answers: ANSWERS, usage }),
      );
      const response = await client({ fetch }).decide(REQUEST);
      assert.deepEqual(response.usage, read);
    }
  });
});

describe("a failed request", () => {
  it("is sent again when the model is busy or broken", async (context) => {
    const { url, received } = await serve(context, (_, count) =>
      count < 3
        ? {
            status: count === 1 ? 429 : 500,
            headers: { "retry-after": "0" },
            body: "",
          }
        : { body: { answers: ANSWERS } },
    );
    const { answers } = await client({ url }).decide(REQUEST);
    assert.deepEqual(answers, ANSWERS);
    assert.equal(received.length, 3);
    assert.deepEqual(received[2], received[0]);
  });

  it("is given up after two more tries, or as many as set", async () => {
    for (const [retries, tries] of [
      [undefined, 3],
      [0, 1],
      [4, 5],
    ] as const) {
      const { fetch, sent } = recorder(() => busy({ "retry-after": "0" }));
      const model = client({
        fetch,
        ...(retries === undefined ? {} : { retries }),
      });
      await assert.rejects(
        model.decide(REQUEST),
        failure("request", "The decision model answered 503: busy", 503),
      );
      assert.equal(sent.length, tries);
    }
  });

  it("is not repeated when the model refuses it", async () => {
    for (const status of [300, 400, 401, 403, 404, 428, 430, 499]) {
      const { fetch, sent } = recorder(
        () => new Response("no", { status, headers: { "retry-after": "0" } }),
      );
      await assert.rejects(
        client({ fetch }).decide(REQUEST),
        failure("request", `The decision model answered ${status}: no`, status),
      );
      assert.equal(sent.length, 1);
    }
  });

  it("says why, in the model's words or the start of its answer", async () => {
    const reasons = [
      [JSON.stringify({ error: { message: "No credits left" } }), /No credits/],
      [JSON.stringify({ error: "No credits" }), /: \{"error":"No credits"\}$/],
      ["x".repeat(1000), /: x{300}$/],
      ["", /answered 402: $/],
    ] as const;
    for (const [body, reason] of reasons) {
      const { fetch } = recorder(() => new Response(body, { status: 402 }));
      await assert.rejects(
        client({ fetch }).decide(REQUEST),
        failure("request", reason, 402),
      );
    }
  });

  it("includes an answer that is not a decisions response", async () => {
    const bodies = [
      "nonsense",
      "{}",
      JSON.stringify({ answers: { c1: { type: "text", text: "yes" } } }),
      JSON.stringify({ answers: { c1: { type: "noul", noul: "high" } } }),
    ];
    for (const body of bodies) {
      const { fetch, sent } = recorder(() => new Response(body));
      const outcome = client({ fetch }).decide(REQUEST);
      await assert.rejects(
        outcome,
        failure(
          "response",
          "The decision model's answer is not a decisions response",
          200,
        ),
      );
      assert.equal(await causeOf(outcome), "ZodError");
      assert.equal(sent.length, 1);
    }
  });

  it("includes a response that came from no server", async () => {
    const { fetch } = recorder(() => Response.error());
    await assert.rejects(
      client({ fetch }).decide(REQUEST),
      failure("request", "The decision model answered 0: ", 0),
    );
  });

  it("includes a model that cannot be reached", async () => {
    const cause = new TypeError("fetch failed");
    let tries = 0;
    const model = client({
      retries: 0,
      fetch: () => {
        tries += 1;
        return Promise.reject(cause);
      },
    });
    await assert.rejects(model.decide(REQUEST), {
      ...failure("request", "The decision model could not be reached"),
      cause,
    });
    assert.equal(tries, 1);
  });

  it("includes a model that does not answer in time", async (context) => {
    const { url } = await serve(context, () => undefined);
    const outcome = client({ url, timeout: 50, retries: 0 }).decide(REQUEST);
    await assert.rejects(
      outcome,
      failure("request", "The decision model could not be reached"),
    );
    assert.equal(await causeOf(outcome), "TimeoutError");
  });
});

describe("the pause before another try", () => {
  async function pauses(
    context: TestContext,
    expected: readonly [failed: () => Response, pause: number][],
  ): Promise<void> {
    context.mock.timers.enable({ apis: ["setTimeout"] });
    const { fetch, sent } = recorder(
      (count) =>
        expected[count - 1]?.[0]() ?? Response.json({ answers: ANSWERS }),
    );
    const { signal } = new AbortController();
    const model = client({ fetch, retries: expected.length });
    const outcome = model.decide(REQUEST, { signal });
    for (const [index, [, pause]] of expected.entries()) {
      await until(() => listeners(signal) === 1);
      if (pause > 0) context.mock.timers.tick(pause - 1);
      await turns(10);
      assert.equal(sent.length, index + 1);
      context.mock.timers.tick(Math.min(pause, 1));
      await until(() => sent.length === index + 2);
    }
    assert.deepEqual((await outcome).answers, ANSWERS);
  }

  it("starts at half a second and doubles", async (context) => {
    await pauses(context, [
      [busy, 500],
      [busy, 1000],
      [busy, 2000],
    ]);
  });

  it("comes as well when the model could not be reached", async (context) => {
    await pauses(context, [
      [unreachable, 500],
      [unreachable, 1000],
    ]);
  });

  it("is as long as the model asks for", async (context) => {
    await pauses(context, [
      [asking("3"), 3000],
      [asking("0.25"), 250],
      [asking("0"), 0],
      [busy, 4000],
    ]);
  });

  it("ignores a wish that is no number of seconds", async (context) => {
    await pauses(context, [
      [asking("Wed, 21 Oct 2026 07:28:00 GMT"), 500],
      [asking("-5"), 1000],
    ]);
  });
});

describe("a signal", () => {
  it("stops the wait for an answer, without another try", async (context) => {
    const reason = new Error("The user left");
    const controller = new AbortController();
    const { url, received } = await serve(context, () => {
      controller.abort(reason);
      return undefined;
    });
    await assert.rejects(
      client({ url }).decide(REQUEST, { signal: controller.signal }),
      reason,
    );
    assert.equal(received.length, 1);
  });

  it("stops a pause", async () => {
    const reason = new Error("The user left");
    const controller = new AbortController();
    const { signal } = controller;
    const { fetch, sent } = recorder(() => busy({ "retry-after": "60" }));
    const outcome = assert.rejects(
      client({ fetch }).decide(REQUEST, { signal }),
      reason,
    );
    await until(() => listeners(signal) === 1);
    controller.abort(reason);
    await outcome;
    assert.equal(sent.length, 1);
    assert.equal(listeners(signal), 0);
  });

  it("stops a pause that would only begin now", async () => {
    const reason = new Error("The user left");
    const controller = new AbortController();
    const { fetch, sent } = recorder(() => {
      controller.abort(reason);
      return busy({ "retry-after": "60" });
    });
    await assert.rejects(
      client({ fetch }).decide(REQUEST, { signal: controller.signal }),
      reason,
    );
    assert.equal(sent.length, 1);
  });

  it("may carry a reason that is no error", async () => {
    const controller = new AbortController();
    const { fetch } = recorder(() => {
      controller.abort("enough");
      return busy();
    });
    await assert.rejects(
      client({ fetch }).decide(REQUEST, { signal: controller.signal }),
      failure("request", "The search was aborted"),
    );
  });

  it("keeps no listener once the request is answered", async () => {
    const { signal } = new AbortController();
    const { fetch, sent } = recorder((count) =>
      count === 1
        ? busy({ "retry-after": "0" })
        : Response.json({ answers: ANSWERS }),
    );
    await client({ fetch }).decide(REQUEST, { signal });
    assert.equal(sent.length, 2);
    assert.equal(listeners(signal), 0);
  });
});

describe("the settings of a client", () => {
  it("allow no other number of retries than 0 or more", () => {
    const refused = failure(
      "configuration",
      "The retries must be an integer of 0 or more",
    );
    for (const retries of [-1, 0.5, NaN]) {
      assert.throws(() => client({ retries }), refused);
    }
  });

  it("allow only a positive timeout", () => {
    const refused = failure("configuration", "The timeout must be positive");
    for (const timeout of [0, -1, NaN]) {
      assert.throws(() => client({ timeout }), refused);
    }
  });
});

describe("openRouter", () => {
  const settings = { apiKey: "secret", model: "tiny" };

  it("sends to OpenRouter's Decisions API", async () => {
    const { fetch, sent } = recorder(() => Response.json({ answers: ANSWERS }));
    await openRouter({ ...settings, fetch }).decide(REQUEST);
    assert.equal(sent[0]?.url, "https://openrouter.ai/api/v1/decisions");
    assert.equal(sent[0].url, OPENROUTER_DECISIONS_URL);
    assert.equal(sent[0].headers.get("authorization"), "Bearer secret");
  });

  it("can send to another address", async () => {
    const { fetch, sent } = recorder(() => Response.json({ answers: ANSWERS }));
    const url = "http://localhost/proxy";
    await openRouter({ ...settings, url, fetch }).decide(REQUEST);
    assert.equal(sent[0]?.url, url);
  });
});

describe("systemOne", () => {
  it("sends to the server's System One path", async () => {
    for (const [url, address] of [
      ["http://localhost:8080", "http://localhost:8080/v1/systemone"],
      ["http://localhost:8080/", "http://localhost:8080/v1/systemone"],
      ["http://localhost/models", "http://localhost/models/v1/systemone"],
      ["http://localhost/models/", "http://localhost/models/v1/systemone"],
    ] as const) {
      const { fetch, sent } = recorder(() =>
        Response.json({ answers: ANSWERS }),
      );
      await systemOne({ url, model: "tiny", fetch }).decide(REQUEST);
      assert.equal(sent[0]?.url, address);
    }
  });
});
