import {
  DecisionSearch,
  topWithRunnerUpBelow,
  Tree,
  type Answer,
  type DecisionModel,
  type DecisionRequest,
  type DecisionResponse,
  type Json,
  type Node,
} from "../src/index.ts";

const SMOOTHING = 0.01;
const STOPWORDS = new Set(
  "a an and do for how i in is it my of on the to".split(" "),
);

type Entries = Readonly<Record<string, Json>>;

const corpus: Node<string>[] = [
  {
    description: "Router",
    children: [
      {
        description: "Change the Wi-Fi password",
        children: [
          {
            description:
              "Open the router page at 192.168.1.1 and sign in as admin.",
            data: "router/wifi-password#1",
          },
          {
            description:
              "Under Wireless, type a new Wi-Fi password and press Save.",
            data: "router/wifi-password#2",
          },
        ],
      },
      {
        description: "Restart the router",
        children: [
          {
            description:
              "Unplug the router, wait ten seconds and plug it in again.",
            data: "router/restart#1",
          },
          {
            description: "The light turns green once the router is online.",
            data: "router/restart#2",
          },
        ],
      },
    ],
  },
  {
    description: "Thermostat",
    children: [
      {
        description: "Set a heating schedule",
        children: [
          {
            description:
              "Open Schedule in the app and add a time and a temperature.",
            data: "thermostat/schedule#1",
          },
          {
            description: "The thermostat follows the schedule every weekday.",
            data: "thermostat/schedule#2",
          },
        ],
      },
      {
        description: "Change the thermostat password",
        children: [
          {
            description: "Open Account in the app and choose Change password.",
            data: "thermostat/password#1",
          },
        ],
      },
    ],
  },
  {
    description: "Camera",
    children: [
      {
        description: "Mount the camera",
        children: [
          {
            description: "Fix the bracket to the wall with the two screws.",
            data: "camera/mount#1",
          },
        ],
      },
      {
        description: "The camera is offline",
        data: "camera/offline",
      },
    ],
  },
];

function isObject(value: Json | undefined): value is Entries {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isList(value: Json | undefined): value is readonly Json[] {
  return Array.isArray(value);
}

function textOf(value: Json | undefined): string {
  return typeof value === "string" ? value : JSON.stringify(value ?? "");
}

function wordsOf(text: string): Set<string> {
  const words = text.toLowerCase().match(/[a-z0-9]+/g) ?? [];
  return new Set(words.filter((word) => !STOPWORDS.has(word)));
}

function candidatesOf(state: Json): Map<number, string> {
  const found = new Map<number, string>();
  const candidates = isObject(state) ? state.candidates : undefined;
  for (const entry of isList(candidates) ? candidates : []) {
    if (isObject(entry) && typeof entry.candidate === "number") {
      found.set(entry.candidate, textOf(entry.description));
    }
  }
  return found;
}

const wordOverlap: DecisionModel = {
  decide(request: DecisionRequest): Promise<DecisionResponse> {
    const { state, questions } = request;
    const query = wordsOf(isObject(state) ? textOf(state.query) : "");
    const candidates = candidatesOf(state);
    const overlap = (reference: Json | undefined): number => {
      const number = isObject(reference) ? reference.candidate : undefined;
      const text = typeof number === "number" ? candidates.get(number) : "";
      const words = wordsOf(text ?? "");
      const shared = [...query].filter((word) => words.has(word));
      return query.size === 0 ? 0 : shared.length / query.size;
    };
    const answers = Object.fromEntries(
      Object.entries(questions).map(([id, question]): [string, Answer] => {
        if (question.type === "noul") {
          return [id, { type: "noul", noul: overlap(question.instructions) }];
        }
        const weights = Object.entries(question.criteria).map(
          ([option, criterion]): [string, number] => [
            option,
            SMOOTHING + overlap(criterion),
          ],
        );
        const total = weights.reduce((sum, [, weight]) => sum + weight, 0);
        const [choice = ""] =
          weights.toSorted((first, second) => second[1] - first[1])[0] ?? [];
        const probabilities = Object.fromEntries(
          weights.map(([option, weight]) => [option, weight / total]),
        );
        return [id, { type: "choice", choice, probabilities }];
      }),
    );
    return Promise.resolve({ answers });
  },
};

const tree = new Tree(corpus);
const search = new DecisionSearch({
  model: wordOverlap,
  tree,
  levels: [{ keep: topWithRunnerUpBelow(0.8) }, { keep: 2 }],
  leaves: { keep: 3, inherit: true },
  rerank: { shortlist: 3 },
});

const question = "How do I change the Wi-Fi password of my router?";
const { hits, stages } = await search.search(question);

console.log(question);
for (const [index, hit] of hits.entries()) {
  const path = tree.ancestors(hit.node).map(({ description }) => description);
  console.log(
    JSON.stringify({
      rank: index + 1,
      passage: hit.node.data,
      path,
      probability: Number(hit.probability.toFixed(3)),
      score: Number(hit.score.toFixed(3)),
      choice: hit.choice === undefined ? null : Number(hit.choice.toFixed(3)),
    }),
  );
}
for (const { kind, depth, candidates, kept, requests } of stages) {
  const descriptions = kept.map(({ node }) => node.data ?? node.description);
  console.log(
    JSON.stringify({ kind, depth, candidates, kept: descriptions, requests }),
  );
}
