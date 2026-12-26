# decision-search

Retriever-free retrieval. `decision-search` finds the passages that answer a
query by walking a corpus hierarchy with a decision model. It implements
DecisionRAG, the method of
[Retriever-Free Retrieval: Navigating Documents with Decision Models](https://arxiv.org/abs/2610.35868)
(Wan, Jünger, Du, Liu, Krishnan and Weinberger, 2026).

A decision model reads a context and a set of questions, and returns a
probability for each answer instead of writing text. One request can carry
hundreds of yes/no questions, all answered in a single pass over the same
context. The package uses that to judge every candidate of a level at once:

- No embedding index and no first-stage retriever. The model reads
  descriptions of topics, then of documents, then the passages themselves.
- Candidates of a level share one context, so their probabilities can be
  compared with each other.
- Each level takes one round of requests, so a search takes about as many
  rounds as the hierarchy has levels, whatever the size of the corpus.

## Install

```sh
npm install decision-search
```

The package is ESM and needs Node.js 22 or newer. It has one dependency,
`zod`. Until it is published, run `npm install --no-workspaces` in this
directory, which also builds it, then install the directory in your project
with `npm install <path>/arc/decision-search`. The flag keeps npm out of the
Bun workspace in `arc/` that the package belongs to for now.

## Quick start

```ts
import { DecisionSearch, Tree, openRouter } from "decision-search";

const tree = new Tree([
  {
    description: "Memento (film)",
    children: [
      {
        description:
          "Memento follows Leonard Shelby, who cannot form new memories.",
        data: "memento#1",
      },
      {
        description:
          "The film was released in 2000 and directed by Christopher Nolan.",
        data: "memento#2",
      },
    ],
  },
  {
    description: "Gladiator (2000 film)",
    children: [
      {
        description:
          "Gladiator follows Maximus, a Roman general betrayed by the emperor's son.",
        data: "gladiator#1",
      },
    ],
  },
]);

const search = new DecisionSearch({
  model: openRouter({
    apiKey: process.env.OPENROUTER_API_KEY ?? "",
    model: "typesafe/jev-1.13",
  }),
  tree,
  levels: [{ keep: 1 }],
  leaves: { keep: 3 },
});

const { hits } = await search.search(
  "Who is the main character in Christopher Nolan's film from the year 2000?",
);
console.log(hits[0]?.node.data);
```

`node examples/offline.ts` runs a whole search without a key or a server, with
a stand-in model that counts shared words.

## How a search goes

1. **Judge a level.** One request shows the model the query and every
   candidate of the level, and asks one yes/no question for each: is this
   candidate relevant? The answers are probabilities.
2. **Keep the best.** The level's budget keeps the top candidates. Everything
   else is pruned with all that lies under it, and is not looked at again.
3. **Go down.** The children of the kept candidates are the next level. Steps
   1 to 3 repeat until only passages are left.
4. **Judge the passages.** All remaining passages are judged together, again
   with one yes/no question each, and the best `keep` of them are the results.
5. **Rerank.** One multiple-choice question over the best few asks which is
   the most relevant. Its probabilities, which sum to 1, order that shortlist.

This is Algorithm 1 of the paper. Steps 1 to 4 use parallel binary judgments,
and step 5 the multiple-choice judgment.

## The corpus tree

A corpus is a tree of nodes:

```ts
interface Node<T = unknown> {
  readonly description: Json;
  readonly children?: readonly Node<T>[];
  readonly data?: T;
}
```

- `description` is what the model reads about the node: the text of a passage,
  the title of a document, a summary of a topic. It is any JSON value, so it
  can be a string or an object such as `{ title, headings }`.
- A node without `children` is a leaf, which is what a search returns. Leaves
  may sit at any depth: a leaf that is reached early waits for step 4. A node
  with an empty `children` list leads nowhere and is never a candidate.
- `data` is yours: an identifier, a URL, the full record.

`new Tree(nodes)` takes the top-level nodes and indexes the tree. A node may
appear only once. The tree answers `parent(node)`, `ancestors(node)`,
`depth(node)`, `order(node)`, `has(node)`, `inOrder(nodes)`, `size` and
`height`. Nodes are compared by identity, so keep the objects you built the
tree from.

## Decision models

A model is anything with a `decide` method:

```ts
interface DecisionModel {
  decide(
    request: DecisionRequest,
    options?: { signal?: AbortSignal },
  ): Promise<DecisionResponse>;
}
```

Two clients come with the package. Both speak the request and answer format
that OpenRouter's Decisions API and System One servers share.

| Function                              | Sends to                                 | Use it for                                                                                 |
| ------------------------------------- | ---------------------------------------- | ------------------------------------------------------------------------------------------ |
| `openRouter({ apiKey, model })`       | `https://openrouter.ai/api/v1/decisions` | Hosted decision models, such as `typesafe/jev-1.13`, which the paper uses                  |
| `systemOne({ url, model, apiKey? })`  | `<url>/v1/systemone`                     | A System One server: llama.cpp's `llama-server` or SGLang with open weights, or TypeSafe's |
| `new DecisionsClient({ url, model })` | `url` as given                           | Any other endpoint with the same format                                                    |

Each client also takes `headers`, `body` (extra fields for every request, such
as OpenRouter's `provider`), `retries` (2 by default, for network errors,
`429` and `5xx`, with a growing pause or the server's `retry-after`),
`timeout` (60,000 milliseconds for each attempt) and `fetch`.

A request and its answer look like this on the wire:

```json
{
  "model": "typesafe/jev-1.13",
  "state": {
    "query": "Who is the main character in Christopher Nolan's film from the year 2000?",
    "candidates": [
      { "candidate": 1, "description": "Memento (film)" },
      { "candidate": 2, "description": "Gladiator (2000 film)" }
    ]
  },
  "questions": {
    "c1": {
      "type": "noul",
      "instructions": {
        "operation": "is_relevant",
        "candidate": 1,
        "to": "query"
      }
    },
    "c2": {
      "type": "noul",
      "instructions": {
        "operation": "is_relevant",
        "candidate": 2,
        "to": "query"
      }
    }
  }
}
```

```json
{
  "answers": {
    "c1": { "type": "noul", "noul": 0.96 },
    "c2": { "type": "noul", "noul": 0.07 }
  },
  "usage": { "input_tokens": 211, "output_tokens": 0, "cost": 0.000009 }
}
```

`noul` is the API's name for a yes/no question, and its answer is the
probability of yes.

## Settings

```ts
new DecisionSearch({
  model,
  tree,
  levels,
  leaves,
  rerank,
  prompt,
  concurrency,
});
```

| Setting       | Default         | Meaning                                                                                                    |
| ------------- | --------------- | ---------------------------------------------------------------------------------------------------------- |
| `model`       | required        | The decision model                                                                                         |
| `tree`        | required        | The corpus                                                                                                 |
| `levels`      | `[]`            | One entry for each level above the passages, top level first. Deeper levels than listed use the last entry |
| `leaves`      | `{}`            | The passage stage, step 4                                                                                  |
| `rerank`      | `{}`            | The multiple-choice stage, step 5, or `false` to leave it out                                              |
| `prompt`      | structured JSON | How the context and the questions are written, see [Prompts](#prompts)                                     |
| `concurrency` | `8`             | How many requests of one search run at the same time                                                       |

Each entry of `levels`, and `leaves`, takes:

| Field     | Default                     | Meaning                                                                                                              |
| --------- | --------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `keep`    | `10`, for `leaves` `20`     | The budget: how many candidates go on, or for `leaves` how many results come back. A number or a function, see below |
| `request` | no limit                    | `{ candidates, size }`: the most candidates, and the most characters of descriptions, that one request carries       |
| `rescore` | none                        | After a stage that needed several requests: judge the best N again, together in one request                          |
| `inherit` | `false`                     | Multiply each probability by the score of the candidate's parent                                                     |
| `prompt`  | the search's                | Other wording for this stage                                                                                         |
| `expand`  | all children, `levels` only | `(kept, rank) => children`: which children of a kept candidate go on                                                 |

`rerank` takes `shortlist` (20 by default: how many of the best results the
choice is made among), `promote` and `prompt`. With `promote: "order"`, the
default, the choice probabilities order the whole shortlist. With
`promote: "first"`, only the chosen passage moves to the top and the others
keep their order, which also works with models that return no probabilities.
Results below the shortlist keep the order of step 4. The shortlist is never
longer than the results, so a `leaves.keep` of 5 also means a choice among 5.

### Budgets

A budget is a number, or a function from the ranked candidates to those that
are kept:

```ts
import {
  DecisionSearch,
  topPerParent,
  topWithRunnerUpBelow,
} from "decision-search";

const search = new DecisionSearch({
  model,
  tree,
  levels: [
    { keep: topWithRunnerUpBelow(0.8) },
    { keep: 10 },
    { keep: topPerParent(8) },
  ],
});
```

| Budget                        | Keeps                                                          |
| ----------------------------- | -------------------------------------------------------------- |
| `10`, `top(10)`               | The ten best                                                   |
| `topPerParent(8)`             | The eight best under each parent                               |
| `above(0.5)`                  | Every candidate with a score of at least 0.5                   |
| `topWithRunnerUpBelow(0.8)`   | The best one, and the runner-up when the best scores below 0.8 |
| `(ranked, tree) => ranked...` | Whatever your function returns                                 |

Pruning cannot be undone within a search, so budgets should lean towards
keeping too much. A larger budget costs more input tokens, not more rounds.

### Levels that are too large for one request

A level may hold more candidates than a model reads at once. `request` splits
it into parallel requests, each with a context of its own. Children of one
parent stay in one request where they fit. A parent with more children than
one request takes has them spread evenly: 41 candidates under a limit of 40
go out as 21 and 20, not as 40 and one that is judged alone.

```ts
const search = new DecisionSearch({
  model,
  tree,
  levels: [
    { keep: 150, request: { candidates: 125 } },
    { keep: 10, request: { size: 60_000 }, rescore: 50 },
  ],
  leaves: { keep: 10, inherit: true },
  rerank: { shortlist: 5 },
});
```

Scores from different requests were not compared with each other by the
model. That is good enough for screening, where only the cut matters. Where
the order matters, `rescore: 50` judges the best 50 again in one shared
request, and those then rank ahead of the rest. The paper finds that about 50
candidates in a request are enough for the shared context to pay off.

`size` counts characters of the candidates' descriptions as JSON, not tokens.
A token is roughly three to four characters of English text, and each
candidate also brings its question and its numbering, which `size` does not
count. Leave room for them: with short descriptions they can be half of a
request.

## Search options

```ts
const result = await search.search(query, { include, signal });
```

- `query` is any JSON value: a question, or an object with the last turns of
  a conversation.
- `include` adds nodes that navigation might not reach. A leaf joins the
  passages of step 4. A node with children counts as kept at its level, so
  its children go on. It keeps the score it was judged with, or 1 when its
  level never showed it to the model. Use `include` for the candidates of
  another retriever, which the paper calls "+ dense candidates", or for pages
  a conversation is already about.
- `signal` aborts the search and its requests.

### Conversations

`Notepad` remembers what earlier turns retrieved, most recent first:

```ts
import { DecisionSearch, Notepad, Tree, type Node } from "decision-search";

async function reply(
  search: DecisionSearch<string>,
  tree: Tree<string>,
  notepad: Notepad<string>,
  turns: readonly string[],
): Promise<Node<string> | undefined> {
  const { hits } = await search.search(
    { turns: turns.slice(-6) },
    { include: notepad.recent(2) },
  );
  const best = hits[0]?.node;
  const page = best === undefined ? undefined : tree.parent(best);
  if (page !== undefined) notepad.note(page);
  return best;
}
```

## Results

```ts
interface SearchResult<T> {
  readonly hits: readonly Hit<T>[];
  readonly stages: readonly StageReport<T>[];
  readonly spending: Spending;
  readonly milliseconds: number;
}
```

- A hit has its `node`, the `probability` of yes from step 4, its `score`,
  which is that probability times the parent's score with `inherit`, and
  `choice`, its probability in step 5 when it was on the shortlist.
- A stage report has its `kind` (`level`, `leaves` or `rerank`), `depth`, the
  number of `candidates` judged, the candidates it `kept` in rank order, and
  its `requests`, `inputTokens`, `cost` and `milliseconds`. Use `kept` to see
  where a search lost the passage you expected, and to set budgets.
- `spending` adds up the stages. `inputTokens` and `cost` are missing when the
  model reports none. Decision models write no output tokens.

A `DecisionSearchError` has a `code`: `configuration` for a wrong setting or a
node that is not in the tree, `request` when the model cannot be reached or
answers with an error (`status` holds the HTTP status), and `response` when
an answer is missing, refused or not a probability.

## Building a hierarchy

Where a corpus has structure, use it: products, documents, headings. Where it
has none, `cluster` builds one from embeddings with k-means, as the paper does
for Wikipedia:

```ts
import { cluster, Tree, type Node } from "decision-search";

async function hierarchy(
  pages: readonly Node<string>[],
  embeddings: readonly number[][],
  summarize: (titles: readonly string[]) => Promise<string>,
): Promise<Tree<string>> {
  const groups = await cluster({
    nodes: pages,
    vectors: embeddings,
    groups: 100,
    size: 100,
    describe: (members) =>
      summarize(members.slice(0, 300).map((page) => String(page.description))),
  });
  return new Tree(groups);
}
```

| Setting       | Default  | Meaning                                                                                                       |
| ------------- | -------- | ------------------------------------------------------------------------------------------------------------- |
| `nodes`       | required | The nodes to group                                                                                            |
| `vectors`     | required | One embedding for each node. The package computes none: bring them from any embedding model                   |
| `groups`      | required | Into how many groups one split divides                                                                        |
| `size`        | none     | The most members a group may have. Larger groups are split again, which gives a deeper tree                   |
| `describe`    | required | Returns a group's description from its members, most typical first. A language model's one-line summary works |
| `seed`        | `1`      | Makes the grouping repeatable                                                                                 |
| `iterations`  | `25`     | The most k-means rounds for one split                                                                         |
| `concurrency` | `8`      | How many descriptions are written at the same time                                                            |

Without `size` the result is one level of `groups` groups. With both at 100,
a million pages become a tree of three levels above the pages. Build the tree
once, offline, and keep it.

## Prompts

By default every request is structured JSON, as shown under
[Decision models](#decision-models): the context is one list of numbered
candidates, and each question names its candidate by number. Below the top
level, a line with `under` comes before each run of candidates and names their
ancestors:

```json
{
  "query": "How do I change the Wi-Fi password?",
  "candidates": [
    { "under": ["Router", "Change the Wi-Fi password"] },
    { "candidate": 1, "description": "Open the router page and sign in." },
    { "candidate": 2, "description": "Under Wireless, type a new password." },
    { "under": ["Router", "Restart the router"] },
    { "candidate": 3, "description": "Unplug the router and wait." }
  ]
}
```

Candidates are listed in the order of the tree, not by score, and each stage
builds a new context without the probabilities of earlier stages. The list is
flat on purpose. With candidates nested inside a group object for each
parent, the open model this package was checked with lost track of them, see
[Verification](#verification).

A prompt has four functions, and `prompt` settings replace any of them, for
the whole search or for one stage:

```ts
import type { Prompt } from "decision-search";

const pages: Partial<Prompt> = {
  relevant: (candidate) =>
    `Is the information needed to answer the user's question on Page ${candidate}?`,
};
const paragraphs: Partial<Prompt> = {
  relevant: (candidate) =>
    `Does Paragraph ${candidate} contain information needed to answer the user's question?`,
  best: () => "Which paragraph answers the user's question best?",
  option: (candidate) => `Paragraph ${candidate}`,
};
```

| Function                 | Returns                                                     |
| ------------------------ | ----------------------------------------------------------- |
| `context(query, groups)` | The shared context of one request                           |
| `relevant(candidate)`    | The instructions of the yes/no question about one candidate |
| `best()`                 | The instructions of the multiple-choice question            |
| `option(candidate)`      | What stands for one candidate among the options             |

The two yes/no questions above are the paper's. A question in plain words can
do better than the default JSON instructions: it did so with the model this
package was checked with, see [Verification](#verification). Try both on your
own data.

## From the paper to the package

| Paper                                                        | Package                                                  |
| ------------------------------------------------------------ | -------------------------------------------------------- |
| Corpus tree and node descriptions (3.1)                      | `Tree`, `Node.description`                               |
| Parallel binary judgments in a shared context (3.2)          | One request for a stage, one `noul` question a candidate |
| Multiple-choice judgment (3.2, B.6)                          | `rerank`                                                 |
| Algorithm 1                                                  | `DecisionSearch.search`                                  |
| Budgets k, results r, shortlist m                            | `levels[].keep`, `leaves.keep`, `rerank.shortlist`       |
| A budget as a probability threshold (3.3, B.2)               | `above`, `topWithRunnerUpBelow`, your own function       |
| Levels too large for one request, rescoring (3.4, B.4)       | `request`, `rescore`                                     |
| A passage's score times its page's (B.5)                     | `inherit`                                                |
| Fewer passages of lower-ranked pages (B.5), long pages (B.4) | `expand`, `topPerParent`                                 |
| Promoting only the chosen passage (B.6)                      | `rerank.promote: "first"`                                |
| Combining with a retriever, "+ dense candidates" (3.4, D.3)  | `include`                                                |
| The conversational notepad (B.2)                             | `Notepad` with `include`                                 |
| A non-uniform tree (3.4)                                     | Leaves at any depth wait for the passage stage           |
| A hierarchy from clustering (3.4, A.4)                       | `cluster`                                                |
| Up to eight requests at once, retries (F)                    | `concurrency`, the clients' `retries`                    |
| Latency and cost for each query (5.4)                        | `stages`, `spending`, `milliseconds`                     |

## What the package does not do

- **It trains no model.** The paper also fine-tunes open-weight judges
  (appendix G). Such a judge works here like any other, through a System One
  server or your own `DecisionModel`.
- **It computes no embeddings.** `cluster` takes them as input.
- **It writes no answers.** A search returns passages. Passing them to a
  generator is the caller's part.

## Verification

Checked on 2026-12-25 with Clef-Flash, an open decision model of 9 billion
parameters in a 4-bit build, served on a laptop by llama.cpp's `llama-server`
and called through `systemOne`. No hosted model was called, so nothing here
measures Jev, the paper's model.

- **Requests.** Every request the client sent to a stand-in server is valid
  against `DecisionsRequest` in OpenRouter's OpenAPI document. The requests to
  the local model were not checked against it.
- **Control flow.** A search over 38 candidates with a shortlist of 10 was
  also written out by hand, request by request. For 48 queries the package
  sent the same requests and returned the same order.
- **Search.** The corpus is the 263 proposal documents of the Nucleoid
  repository, each described by its title and the start of its abstract. The
  queries are 18 one-line feature summaries, each with one right document.

  | Search                                        | Right document first | Documents the model read | Requests | Input tokens |
  | --------------------------------------------- | -------------------- | ------------------------ | -------- | ------------ |
  | BM25                                          | 12 of 18             |                          |          |              |
  | Embeddings, `all-MiniLM-L6-v2`                | 11 of 18             |                          |          |              |
  | No hierarchy: every document                  | 17 of 18             | 263                      | 9.0      | 42,900       |
  | Five categories of the repository, three kept | 16 of 18             | 165                      | 8.7      | 29,100       |
  | 16 clusters from `cluster`, four kept         | 15 of 18             | 67                       | 5.4      | 16,600       |

  With clusters, the three misses are documents whose cluster was not among
  the four kept. Every document that reached the last stage came out first.
  Requests held at most 40 candidates, the best 20 were judged again together,
  and the choice was made among the best 10.

- **Layout.** The same 24 candidates from about eight clusters, in one
  request: as one flat list with `under` lines, the right document came first
  for 16 of 18 queries. Nested inside a group object for each cluster, it came
  first for 8.
- **Wording.** The same 40 candidates in one request: with the default JSON
  instructions the right document came first for 14 of 18 queries, with "Is
  candidate N relevant to the query?" for 17. It was among the first three
  for all 18 either way, and the choice then picks among those.

Eighteen queries and one small model are little to go by. Measure on your own
corpus before you set budgets.

Since 2026-12-26 the agentic ARC solver searches its datasets with
`typesafe/jev-1.16` through `openRouter`. Its
[README](../agentic/README.md#verification) compares six hosted models on that
search.

## Examples

| File                   | Shows                                                                                                       |
| ---------------------- | ----------------------------------------------------------------------------------------------------------- |
| `examples/offline.ts`  | A whole search over a small help center, with a stand-in model. Needs nothing: `npm run example`            |
| `examples/markdown.ts` | A folder of Markdown files as a tree of pages, sections and paragraphs, searched with a real decision model |

```sh
OPENROUTER_API_KEY=... node examples/markdown.ts ../../docs "How do suppose blocks work?"
DECISION_SEARCH_URL=http://127.0.0.1:8080 node examples/markdown.ts ../../docs "How do suppose blocks work?"
```

`DECISION_SEARCH_MODEL` names another model than `typesafe/jev-1.13`. The
example prints the pages and sections each level kept, then the passages, so
a wrong turn shows where it was taken. It describes a page by its title
alone, which is little for a small model to judge by: in the measured runs
above, each document also showed the start of its abstract.

## Development

```sh
npm install --no-workspaces
npm run typecheck
npm run lint
npm run build
npm run example
```

`npm run build` writes `dist/`, which is all that is published. The sources
are TypeScript that Node.js runs as it is, so the examples need no build.
There is no automated test suite: the package lives in the ARC project, which
keeps none. It is checked by the type checker, the linter, the build and runs
against real decision models.

## License

Apache-2.0
