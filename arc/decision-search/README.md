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
   with one yes/no question each. The results are all of them, best first.
   [`relevance` and `keep`](#relevance-and-number) limit them to those that are
   relevant enough, and to that many from the top.
5. **Rerank.** One multiple-choice question over the best few asks which is
   the most relevant. Its probabilities, which sum to 1, order that shortlist.

This is Algorithm 1 of the paper. Steps 1 to 4 use parallel binary judgments,
and step 5 the multiple-choice judgment.

### Process flow

The first diagram shows these steps. Every box begins with who does the step, and
its color and shape repeat that:

- `MODEL`, purple with round corners: the decision model.
- `CODE`, gray with square corners: TypeScript. The hexagon is its decision.

A dashed arrow is the way that an error takes.

```mermaid
---
title: "decision-search · Go down the tree and keep the best of each level"
config:
  flowchart:
    wrappingWidth: 240
    padding: 8
    nodeSpacing: 20
    rankSpacing: 18
    titleTopMargin: 14
    subGraphTitleMargin:
      top: 2
      bottom: 8
---
flowchart TB
    subgraph FLOW[" "]
        direction LR
        subgraph DOWN["Steps 1 to 3 · once for each level · src/search.ts"]
            direction TB
            start(["<b>search(query)</b><br/>The corpus is a tree, such as topics, documents and passages, or a flat list of passages. Each node has a description"])
            level{{"Topics or documents<br/>on this level?"}}
            judge("MODEL · <b>1 · Judge the level</b><br/>Reads the query and the description of every candidate, and answers one yes/no question for each: is it relevant?")
            keep["CODE · <b>2 · Keep the best</b><br/>Sorts them by the probability of yes and keeps the best, by default 10. The rest is dropped with all that is under it, so the model never reads that"]
            down["CODE · <b>3 · Go down</b><br/>The children of the kept ones are the next level. Passages among them wait for step 4"]
            start --> level
            level -->|yes| judge
            judge --> keep --> down
            down -->|next level| level
        end

        subgraph FIND["Steps 4 and 5 · once · src/search.ts"]
            direction TB
            passages("MODEL · <b>4 · Judge the passages</b><br/>Reads the query and all passages that were reached, and answers one yes/no question for each")
            results["CODE · <b>Keep the results</b><br/>Sorts them by the probability of yes and keeps all. The settings <b>relevance</b> and <b>keep</b> set the least probability and the most results"]
            rerank("MODEL · <b>5 · Rerank</b><br/>One multiple-choice question about the best 20: which one is the most relevant? Their shares add up to 100%")
            order["CODE · <b>Sort by share</b><br/>The highest share comes first. Results outside the choice stay below, in their old order"]
            done(["<b>hits</b>: the passages, best first<br/><b>stages</b>: what each step kept<br/><b>spending</b>: requests, tokens, cost"])
            passages --> results --> rerank --> order --> done
        end

        subgraph INSIDE["Inside every MODEL step · src/judge.ts, src/client.ts"]
            direction TB
            pack["CODE · <b>Split</b><br/>Steps 1 and 4, when a limit is set and the candidates exceed it: several requests, by default at most 8 at a time"]
            send["CODE · <b>Send</b><br/>JSON over HTTP: <b>state</b> has the query and the numbered candidates, <b>questions</b> one question for each, or the choice"]
            answer("MODEL · <b>Answer</b><br/>Reads everything once and answers all questions together, with probabilities and no text")
            check["CODE · <b>Check</b><br/>Every question has its answer, and every probability is between 0 and 1"]
            fails(["SEARCH FAILS<br/>DecisionSearchError"])
            pack --> send --> answer --> check
            answer -.->|"no connection, no<br/>answer in 60 s, 429 or<br/>5xx: at most 2 more tries"| send
            answer -.-> fails
            check -.-> fails
        end

        DOWN --->|"no: only<br/>passages<br/>left"| FIND
        FIND ~~~ INSIDE
    end

    subgraph LEGEND["Who does a step"]
        direction LR
        kmodel("MODEL · The decision model")
        kcode["CODE · TypeScript in src/"]
        kfail["Dashed arrow: an error"]
        kmodel ~~~ kcode ~~~ kfail
    end

    FLOW ~~~ LEGEND

    classDef start fill:#e4f1ff,stroke:#3468a3,color:#162a42
    classDef model fill:#d9c8f5,stroke:#6a3fb0,color:#2a1650
    classDef code fill:#f5f8fc,stroke:#70869e,color:#162a42
    classDef done fill:#def7ec,stroke:#158361,color:#10503e
    classDef failed fill:#fff0eb,stroke:#bc4933,color:#7e291b
    classDef note fill:none,stroke:none,color:#162a42
    classDef group fill:none,stroke:#70869e
    classDef bare fill:none,stroke:none
    class start start
    class judge,passages,rerank,answer,kmodel model
    class level,keep,down,results,order,pack,send,check,kcode code
    class done done
    class fails failed
    class kfail note
    class DOWN,FIND,INSIDE,LEGEND group
    class FLOW bare
```

The numbers are the defaults. Step 5 is left out with `rerank: false`, and when
there are fewer than two results. The drawing leaves out what is optional, such as
`rescore`, `inherit` and a level's `relevance` from the [settings](#settings) and
`include` from the [search options](#search-options).

The second diagram follows one search: the one that `npm run example` runs over a
small help center, with a stand-in for the decision model. `examples/offline.ts`
has its corpus and its settings.

```mermaid
---
title: "decision-search · The same steps on an example (npm run example)"
config:
  flowchart:
    wrappingWidth: 196
    padding: 8
    nodeSpacing: 16
    rankSpacing: 34
    titleTopMargin: 14
    subGraphTitleMargin:
      top: 2
      bottom: 8
---
flowchart TB
    subgraph FLOW[" "]
        direction LR
        query(["<b>Query</b><br/>How do I change the Wi-Fi password of my router?"])

        subgraph ONE["Steps 1 to 3 · Topics"]
            ask1("MODEL · <b>Request 1</b><br/>Is each of the 3 topics relevant?")
            router["<b>20%</b><br/>Router"]
            thermostat["<b>0%</b><br/>Thermostat"]
            camera["<b>0%</b><br/>Camera"]
            keep1["CODE · <b>Keep</b><br/>The best one, and the next one too when the best is below 80%. Of equal ones, the first in the tree"]
        end

        subgraph TWO["Steps 1 to 3 · Documents"]
            ask2("MODEL · <b>Request 2</b><br/>Is each of the 4 documents in the kept topics relevant?")
            wifi["<b>80%</b><br/>Change the Wi-Fi password"]
            restart["<b>20%</b><br/>Restart the router"]
            schedule["<b>0%</b><br/>Set a heating schedule"]
            account["<b>40%</b><br/>Change the thermostat password"]
            keep2["CODE · <b>Keep</b><br/>The best two"]
        end

        subgraph THREE["Step 4 · Passages"]
            ask3("MODEL · <b>Request 3</b><br/>Is each of the 3 passages in the kept documents relevant?")
            sign["<b>20%</b> × 80% = 16%<br/>Open the router page at 192.168.1.1 and sign in as admin."]
            type["<b>60%</b> × 80% = 48%<br/>Under Wireless, type a new Wi-Fi password and press Save."]
            choose["<b>40%</b> × 40% = 16%<br/>Open Account in the app and choose Change password."]
            keep3["CODE · <b>Keep</b><br/>The best three, after multiplying by the probability of their document"]
        end

        subgraph FOUR["Step 5 · Rerank"]
            ask4("MODEL · <b>Request 4</b><br/>Which of the 3 is the most relevant?")
            hits["<b>1st, 50%</b><br/>Under Wireless, type …<br/><br/><b>2nd, 33%</b><br/>Open Account in the app …<br/><br/><b>3rd, 17%</b><br/>Open the router page …"]
            keep4["CODE · <b>Sort by share</b>"]
        end

        query ~~~ ask1
        ask1 ~~~ ask2 ~~~ ask3 ~~~ ask4
        query --> router
        query --> thermostat
        query --> camera
        router --> wifi
        router --> restart
        thermostat --> schedule
        thermostat --> account
        wifi --> sign
        wifi --> type
        account --> choose
        sign --> hits
        type --> hits
        choose --> hits
        query ~~~ keep1
        keep1 ~~~ keep2 ~~~ keep3 ~~~ keep4
    end

    subgraph KEY["How to read it"]
        direction LR
        kkept["Kept"]
        kdropped["Dropped, with<br/>all that is under it"]
        kwords["A stand-in answers here instead of the decision model. It counts how many words of the query a description has"]
        kcount["Without small words, the query has 5: change, wi, fi, password and router. “Change the Wi-Fi password” has 4 of them, so 80%"]
        kread["Of the 17 nodes in the tree, the model read 10. Of the 9 passages, it read only 3"]
        kkept ~~~ kdropped ~~~ kwords ~~~ kcount ~~~ kread
    end

    FLOW ~~~ KEY

    classDef start fill:#e4f1ff,stroke:#3468a3,color:#162a42
    classDef model fill:#d9c8f5,stroke:#6a3fb0,color:#2a1650
    classDef code fill:#f5f8fc,stroke:#70869e,color:#162a42
    classDef kept fill:#def7ec,stroke:#158361,color:#10503e
    classDef dropped fill:#ffffff,stroke:#9aa7b5,color:#5b6773,stroke-dasharray:4
    classDef done fill:#def7ec,stroke:#158361,color:#10503e,stroke-width:3px
    classDef note fill:none,stroke:none,color:#162a42
    classDef group fill:none,stroke:#70869e
    classDef bare fill:none,stroke:none
    class query start
    class ask1,ask2,ask3,ask4 model
    class keep1,keep2,keep3,keep4 code
    class router,thermostat,wifi,account,sign,type,choose,kkept kept
    class camera,restart,schedule,kdropped dropped
    class hits done
    class kwords,kcount,kread note
    class ONE,TWO,THREE,FOUR,KEY group
    class FLOW bare
```

#### Printable version

The two diagrams are the source of [process.pdf](process.pdf), one page for each.
Whenever the package changes, the same change brings them in step with it and
regenerates the PDF. The PDF stays as it is only when both diagrams still show the
package correctly. Never edit it by hand. Run this in this directory in
PowerShell 7, with Mermaid CLI 11.12.0, Chromium and PyMuPDF installed locally:

````powershell
$fence = '(?ms)^```mermaid[ \t]*\r?\n(.*?)^```[ \t]*\r?$'
$charts = [regex]::Matches((Get-Content -Raw -Encoding utf8 README.md), $fence)
if ($charts.Count -ne 2) { throw 'Expected two Mermaid diagrams.' }
$pages = foreach ($index in 0..1) {
  $page = Join-Path ([IO.Path]::GetTempPath()) "decision-search-$index.pdf"
  $charts[$index].Groups[1].Value |
    mmdc -i - -o $page --pdfFit --width 1240 | Out-Host
  if ($LASTEXITCODE) { throw "Mermaid CLI drew no page for diagram $index." }
  $page
}
python -m pymupdf join -output process.pdf $pages
Remove-Item $pages
````

In the sources, longer arrows and invisible links (`~~~`) only set where the
parts stand on the page. For the second page, `npm run example` prints the results
and what each step kept. The probabilities of the topics and documents come from
counting the words, as the page explains.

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

| Field       | Default                                   | Meaning                                                                                                        |
| ----------- | ----------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| `relevance` | none                                      | The least score, from `0` to `1`, with which a candidate goes on, or for `leaves` comes back                   |
| `keep`      | all, `10` for a level without `relevance` | The budget: at most how many of them go on or come back, from the top. A number or a function                  |
| `request`   | no limit                                  | `{ candidates, size }`: the most candidates, and the most characters of descriptions, that one request carries |
| `rescore`   | none                                      | After a stage that needed several requests: judge the best N again, together in one request                    |
| `inherit`   | `false`                                   | Multiply each probability by the score of the candidate's parent                                               |
| `prompt`    | the search's                              | Other wording for this stage                                                                                   |
| `expand`    | all children, `levels` only               | `(kept, rank) => children`: which children of a kept candidate go on                                           |

`rerank` takes `shortlist` (20 by default: how many of the best results the
choice is made among), `promote` and `prompt`. With `promote: "order"`, the
default, the choice probabilities order the whole shortlist. With
`promote: "first"`, only the chosen passage moves to the top and the others
keep their order, which also works with models that return no probabilities.
Results below the shortlist keep the order of step 4. The shortlist is never
longer than the results, so a `leaves.keep` of 5 also means a choice among 5.

### Relevance and number

`relevance` says how relevant a result has to be, and `keep` how many there may
be. Either can be left out:

| `leaves`                       | Results                                      |
| ------------------------------ | -------------------------------------------- |
| `{ relevance: 0.5 }`           | Every passage with a score of at least 0.5   |
| `{ relevance: 0.5, keep: 10 }` | The ten best of those                        |
| `{ keep: 10 }`                 | The ten best passages, whatever their scores |
| `{}`                           | Every passage that the search reached        |

An entry of `levels` takes both in the same way, with one difference: without
either, the ten best go on. Otherwise a search would read the whole tree.

- **The score** is the model's probability of yes, or with `inherit` that
  probability times the parent's score.
- **There may be no result.** When no passage reaches `relevance`, `hits` is
  empty and step 5 is left out.
- **The edge is not sharp.** A hosted model may answer equal requests with
  slightly different probabilities, so a passage close to `relevance` can be
  found by one search and not by the next. What a good value is depends on the
  model and the corpus: measure it on your own.

### Budgets

A budget is a number, or a function from the ranked candidates to those that
are kept. With `relevance`, the function gets only those that reach it:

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

`relevance: 0.5` keeps the same candidates as `keep: above(0.5)`, and leaves
`keep` free for a number.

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
| A budget as a probability threshold (3.3, B.2)               | `relevance`, `above`, `topWithRunnerUpBelow`, a function |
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
`typesafe/jev-1.16` through `openRouter`, and since 2027-01-01 with a `relevance`
of 0.5 and no number. Its [README](../agentic/README.md#verification) compares
six hosted models on that search and shows what the `relevance` brings.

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
npm test
npm run build
npm run example
```

`npm run build` writes `dist/`, which is all that is published. The sources
are TypeScript that Node.js 22.18 or newer runs as it is, so the tests and the
examples need no build.

A change to the package also updates its diagrams and [process.pdf](process.pdf),
see [Printable version](#printable-version).

### Tests

`npm test` runs the suite in `test/` with Node's own test runner and measures
what it covers. The goal is always 100% of the lines, branches and functions in
`src/`. `npm test` fails below that, and its last table names the lines that are
missing. A change to the package brings the tests to that goal as well: with
tests of what the package promises, and without code that no input can reach.

No test calls a real decision model or needs a key. A scripted model answers the
searches after it has checked each request, and a local HTTP server stands in for
the endpoint of the clients. The suite also runs both examples, so it fails when
`examples/offline.ts` no longer prints what [process.pdf](process.pdf) shows.

GitHub Actions runs the type checker, the linter and the tests with Node.js 22,
24 and 26 on every push to `main` and every pull request that changes the
package. The workflow is `.github/workflows/decision-search.yml`.

## License

Apache-2.0
