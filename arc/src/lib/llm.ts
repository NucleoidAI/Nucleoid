import { readFileSync } from "node:fs";
import { join } from "node:path";
import { v4 as uuid } from "uuid";
import { z } from "zod";
import * as dataset from "../dataset";

const adapter = z.enum(["opencode", "openrouter"]).default("opencode");

export async function prepare({
  operation,
  direct_openrouter = false,
  puzzle_id = "3aa6fb7a",
  only_puzzle_dataset = false,
  few_shot = (file) => file,
  messages = [],
  grammar = false,
}) {
  const selected = adapter.safeParse(process.env.ARC_LLM_ADAPTER);
  if (!selected.success) {
    throw new Error("ARC_LLM_ADAPTER must be opencode or openrouter");
  }

  const context = [
    { role: "system", content: JSON.stringify({ control_id: uuid() }) },
  ];

  if (grammar) {
    context.push({
      role: "system",
      content: JSON.stringify({
        Grammar: readFileSync(join(__dirname, "..", "..", "arc.ebnf"), "utf8"),
      }),
    });
  }

  if (few_shot) {
    const examples = JSON.parse(
      dataset.document(puzzle_id, only_puzzle_dataset)
    );
    context.push({
      role: "system",
      content: JSON.stringify({ few_shot: examples.map(few_shot) }),
    });
  }

  const route = direct_openrouter ? "openrouter" : selected.data;
  const client =
    route === "opencode"
      ? await import("./opencode.ts")
      : await import("./openrouter.ts");
  const request = { operation, messages: [...context, ...messages] };
  return {
    adapter: route,
    generate: () => client.generate(request),
    implement:
      "implement" in client
        ? (instance_name: string, validate) =>
            client.implement({ ...request, instance_name, validate })
        : undefined,
  };
}

export async function generate(options: Parameters<typeof prepare>[0]) {
  const request = await prepare(options);
  return request.generate();
}
