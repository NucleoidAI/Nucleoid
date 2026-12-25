import { readdir, readFile } from "node:fs/promises";
import { basename, join, relative } from "node:path";
import {
  DecisionSearch,
  openRouter,
  systemOne,
  Tree,
  type DecisionModel,
  type Json,
  type Node,
} from "../src/index.ts";

const PASSAGE_LENGTH = 600;
const LABEL_LENGTH = 70;
const PAPER_MODEL = "typesafe/jev-1.13";
const HEADING = /^#{1,6}\s+(.+)$/;
const FIRST_HEADING = /^#{1,6}\s+(.+)$/m;
const REQUEST = { candidates: 40, size: 12_000 };

interface Source {
  readonly file: string;
  readonly heading: string;
}

interface Section {
  readonly heading: string;
  readonly lines: string[];
}

function labelOf(description: Json): string {
  const text =
    typeof description === "string" ? description : JSON.stringify(description);
  return text.slice(0, LABEL_LENGTH);
}

function modelFromEnvironment(): DecisionModel | undefined {
  const {
    DECISION_SEARCH_URL: url,
    DECISION_SEARCH_MODEL: model,
    OPENROUTER_API_KEY: apiKey,
  } = process.env;
  if (url !== undefined) return systemOne({ url, model: model ?? "local" });
  if (apiKey !== undefined) {
    return openRouter({ apiKey, model: model ?? PAPER_MODEL });
  }
  return undefined;
}

function sectionsOf(title: string, text: string): Section[] {
  const sections: Section[] = [{ heading: title, lines: [] }];
  for (const line of text.split(/\r?\n/)) {
    const heading = HEADING.exec(line)?.[1];
    if (heading === undefined) sections.at(-1)?.lines.push(line);
    else sections.push({ heading, lines: [] });
  }
  return sections;
}

function pageOf(file: string, text: string): Node<Source> | undefined {
  const title = FIRST_HEADING.exec(text)?.[1]?.trim() ?? basename(file);
  const children = sectionsOf(title, text).flatMap(
    ({ heading, lines }): Node<Source>[] => {
      const passages = lines
        .join("\n")
        .split(/\n\s*\n/)
        .map((passage) => passage.trim().slice(0, PASSAGE_LENGTH))
        .filter((passage) => passage.length > 0)
        .map((description): Node<Source> => ({
          description,
          data: { file, heading },
        }));
      return passages.length === 0
        ? []
        : [{ description: heading, children: passages }];
    },
  );
  return children.length === 0 ? undefined : { description: title, children };
}

async function corpusOf(directory: string): Promise<Node<Source>[]> {
  const entries = await readdir(directory, { recursive: true });
  const files = entries
    .filter((entry) => entry.endsWith(".md") && !entry.includes("node_modules"))
    .sort();
  const pages = await Promise.all(
    files.map(async (file) =>
      pageOf(
        relative(".", join(directory, file)),
        await readFile(join(directory, file), "utf8"),
      ),
    ),
  );
  return pages.filter((page) => page !== undefined);
}

const [directory, ...asked] = process.argv.slice(2);
const question = asked.join(" ");
const model = modelFromEnvironment();

if (directory === undefined || question === "" || model === undefined) {
  console.log(
    "Usage: node examples/markdown.ts <directory> <question>, with OPENROUTER_API_KEY or DECISION_SEARCH_URL set",
  );
  process.exitCode = 1;
} else {
  const tree = new Tree(await corpusOf(directory));
  const search = new DecisionSearch({
    model,
    tree,
    levels: [
      { keep: 5, request: REQUEST, rescore: 30 },
      { keep: 8, request: REQUEST },
    ],
    leaves: { keep: 5, request: REQUEST, inherit: true },
    rerank: { shortlist: 5 },
  });
  const { hits, stages, spending, milliseconds } =
    await search.search(question);

  for (const { kind, depth, kept } of stages) {
    if (kind !== "level") continue;
    console.log(
      JSON.stringify({
        level: depth,
        kept: kept.map(
          ({ node, score }) =>
            `${score.toFixed(2)} ${labelOf(node.description)}`,
        ),
      }),
    );
  }
  for (const [index, { node, score, choice }] of hits.entries()) {
    console.log(
      JSON.stringify({
        rank: index + 1,
        ...node.data,
        score: Number(score.toFixed(3)),
        choice: choice === undefined ? null : Number(choice.toFixed(3)),
        passage: node.description,
      }),
    );
  }
  console.log(
    JSON.stringify({
      pages: tree.roots.length,
      nodes: tree.size,
      stages: stages.map(({ kind, candidates, kept, requests }) => ({
        kind,
        candidates,
        kept: kept.length,
        requests,
      })),
      requests: spending.requests,
      inputTokens: spending.inputTokens ?? null,
      cost: spending.cost ?? null,
      seconds: Number((milliseconds / 1000).toFixed(2)),
    }),
  );
}
