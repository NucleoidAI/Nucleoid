import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { join } from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";
import type { DecisionRequest } from "../src/index.ts";
import { scripted, serve } from "./support.ts";

const ROOT = fileURLToPath(new URL("../", import.meta.url));

interface Output {
  readonly code: number | null;
  readonly lines: readonly string[];
}

function example(
  name: string,
  args: readonly string[] = [],
  variables: NodeJS.ProcessEnv = {},
): Promise<Output> {
  const env = {
    ...process.env,
    NODE_V8_COVERAGE: undefined,
    OPENROUTER_API_KEY: undefined,
    DECISION_SEARCH_URL: undefined,
    DECISION_SEARCH_MODEL: undefined,
    ...variables,
  };
  return new Promise((resolve) => {
    const child = execFile(
      process.execPath,
      [join("examples", name), ...args],
      { cwd: ROOT, env, timeout: 30_000 },
      (_, output) => {
        resolve({ code: child.exitCode, lines: output.trim().split("\n") });
      },
    );
  });
}

describe("examples/offline.ts", () => {
  it("prints the search that process.pdf shows", async () => {
    const { code, lines } = await example("offline.ts");
    assert.equal(code, 0);
    const [question, ...rest] = lines;
    assert.equal(question, "How do I change the Wi-Fi password of my router?");
    assert.deepEqual(
      rest.map((line): unknown => JSON.parse(line)),
      [
        {
          rank: 1,
          passage: "router/wifi-password#2",
          path: ["Router", "Change the Wi-Fi password"],
          probability: 0.6,
          score: 0.48,
          choice: 0.496,
        },
        {
          rank: 2,
          passage: "thermostat/password#1",
          path: ["Thermostat", "Change the thermostat password"],
          probability: 0.4,
          score: 0.16,
          choice: 0.333,
        },
        {
          rank: 3,
          passage: "router/wifi-password#1",
          path: ["Router", "Change the Wi-Fi password"],
          probability: 0.2,
          score: 0.16,
          choice: 0.171,
        },
        {
          kind: "level",
          depth: 1,
          candidates: 3,
          kept: ["Router", "Thermostat"],
          requests: 1,
        },
        {
          kind: "level",
          depth: 2,
          candidates: 4,
          kept: ["Change the Wi-Fi password", "Change the thermostat password"],
          requests: 1,
        },
        {
          kind: "leaves",
          depth: 3,
          candidates: 3,
          kept: [
            "router/wifi-password#2",
            "router/wifi-password#1",
            "thermostat/password#1",
          ],
          requests: 1,
        },
        {
          kind: "rerank",
          depth: 3,
          candidates: 3,
          kept: [
            "router/wifi-password#2",
            "thermostat/password#1",
            "router/wifi-password#1",
          ],
          requests: 1,
        },
      ],
    );
  });
});

describe("examples/markdown.ts", () => {
  it("searches a folder of Markdown files with a real server", async (context) => {
    const password = "Set the password on the router page.";
    const model = scripted({
      relevance: { Router: 0.5, "Wi-Fi": 0.5, [password]: 0.8 },
      shares: { [password]: 1 },
    });
    const { url, received } = await serve(context, async ({ body }) => {
      const { answers } = await model.decide(body as DecisionRequest);
      return { body: { answers, usage: { input_tokens: 50, cost: 0.25 } } };
    });
    const folder = join("test", "fixtures", "help");
    const { code, lines } = await example(
      "markdown.ts",
      [folder, "How", "do", "I", "set", "the", "password?"],
      { DECISION_SEARCH_URL: url },
    );

    assert.equal(code, 0);
    assert.deepEqual(
      received.map((request) => request.url),
      ["/v1/systemone", "/v1/systemone", "/v1/systemone", "/v1/systemone"],
    );
    assert.deepEqual(model.requests[0]?.state, {
      query: "How do I set the password?",
      candidates: [
        { candidate: 1, description: "Camera" },
        { candidate: 2, description: "Router" },
      ],
    });
    const printed = lines.map((line): unknown => JSON.parse(line));
    assert.deepEqual(printed.slice(0, 3), [
      { level: 1, kept: ["0.50 Router", "0.00 Camera"] },
      {
        level: 2,
        kept: ["0.50 Router", "0.50 Wi-Fi", "0.00 Mount", "0.00 Restart"],
      },
      {
        rank: 1,
        file: join(folder, "router.md"),
        heading: "Wi-Fi",
        score: 0.4,
        choice: 1,
        passage: password,
      },
    ]);
    const { seconds, ...summary } = printed.at(-1) as Record<string, unknown>;
    assert.equal(typeof seconds, "number");
    assert.deepEqual(summary, {
      pages: 2,
      nodes: 11,
      stages: [
        { kind: "level", candidates: 2, kept: 2, requests: 1 },
        { kind: "level", candidates: 4, kept: 4, requests: 1 },
        { kind: "leaves", candidates: 5, kept: 5, requests: 1 },
        { kind: "rerank", candidates: 5, kept: 5, requests: 1 },
      ],
      requests: 4,
      inputTokens: 200,
      cost: 1,
    });
  });

  it("explains itself when something is missing", async () => {
    const { code, lines } = await example("markdown.ts", ["docs", "Why?"]);
    assert.equal(code, 1);
    assert.match(lines[0] ?? "", /^Usage: node examples\/markdown\.ts/);
  });
});
