# nuc-arc

`arc/` is the Bun workspace for two ARC solvers. They share the puzzles in
[`data/`](data/), progress records in [`docs/`](docs/), and one collection of
[instruction datasets](dataset/) with its [grammar](arc.ebnf) and
[PDF](dataset.pdf). See the [process flow](#process-flow) of each version or
the [printable version](process.pdf).

| Command in `arc/`                          | Solver                                                                                                | Run logs        |
| ------------------------------------------ | ----------------------------------------------------------------------------------------------------- | --------------- |
| `bun start <id>` or `bun run agentic <id>` | [agentic](agentic/README.md), the default solver: a coding agent chooses workbench tools              | `agentic/logs/` |
| `bun run static <id>`                      | [static](static/), the reference solver, kept to be read: fixed pipeline with direct OpenRouter calls | `logs/`         |

[`benchmark/llm/`](benchmark/llm/) is a baseline, not a solver: `bun run llm <id>`
in `arc/`, or `bun start <id>` in that directory, sends the training pairs and
the test input to the same model in one plain prompt, without Nucleoid, and
scores the answer with the same [difference](#9-compare-the-result). It shows
the prompt, the reply and both grids, and keeps no log. The model answers
without reasoning by default; `--reasoning` turns it on, with the settings that
[`agentic` uses](agentic/README.md#reasoning).

[`benchmark/opencode/`](benchmark/opencode/) is the same baseline through
OpenCode, with `bun run opencode <id>`: the same prompt, model, settings and
score. OpenCode adds its default instructions and a note about the run, and the
agent has no tools and an empty working directory, because with files, a shell
or the web it could look up the test output. It needs `bun install` in `arc/`.

**Solving a puzzle makes paid model requests.** Omit the ID to use the
solver's default puzzle: `puzzle_id` in
[`agentic/arc.config.json`](agentic/arc.config.json), which
[`/arc-dataset`](#arc-dataset-command) sets to each puzzle it runs, or for
`static` in [`arc.config.json`](arc.config.json). Each solver also has a local
`start` script. Both use `arc/.env` by default. Set `OPENROUTER_API_KEY` there
or in the process environment. Existing process variables take precedence.

As its first step, `agentic` [searches](agentic/README.md#the-search) the
instruction datasets for the ones most like the puzzle and lists them in the
terminal. Its agent then starts with them.

OpenCode runs the agent of `agentic`. With `--conductor pi` or
`--conductor qwen-code`, Pi or Qwen Code runs it instead, under the
[same settings](agentic/README.md#conductors). `--no-loop` runs it
[without the loop](agentic/README.md#without-the-loop) that decides what follows
a failure. `--reasoning` lets its model [reason](agentic/README.md#reasoning)
before each answer and shows the chain of thought in the terminal. It is off by
default.

The ARC agents run `agentic` without asking for approval and without a limit on
number or cost. They run it with OpenCode only, never with another harness, and
they never run `static` on a puzzle. These rules are in the
[ARC instructions](../.claude/rules/arc.instructions.md#paid-runs-need-no-approval).

The former `arc/` solver, later `ref/` and then `v0/`, now lives in `static/`,
and the former `arc3/`, later `v1/`, in `agentic/`. The `v2/` and `v3/` that
earlier commits and records name were removed. In historical progress records,
`src/dataset/` refers to the shared [`dataset/`](dataset/) directory.

## Run logs and retries

Each solver checkpoints `<id>.log.json` in its log directory as it works.
Starting another run of the same puzzle saves the previous file under
`history/<id>/`. Each checkpoint replaces the latest file atomically. Check
`solver`, `puzzle_id`, `started_at`, `updated_at`, `stage` and `status`:

| Status | Meaning |
| --- | --- |
| `running` | Work so far. A forced stop can leave this last checkpoint. |
| `failed` | The run stopped with `error` and `exception`, not a score. |
| `completed` | The run finished. A scored run matches only at `difference: 0` (`outcome.difference` in `agentic`). |

`static` keeps learned objects in `train.dataset`, rejected attempts in
`attempts` (including the last failure), and unfinished work in
`current_attempt`. The `events` timeline records successful executions with
their instances and states, usage, and what happened to each synthesized
copy. `synthesized` holds the validated pairs, also appended to `train.dataset`
for prediction. Test objects and drawings are saved as they arrive.
For `agentic`, see [the workbench journal](agentic/README.md#how-a-run-goes).
Treat logs and terminal captures as private: they can include scoring grids
and annotated examples. Never use expected answers to guide a retry.

## Development

Use Bun and Node.js 24.11.1 or newer. From the repository root:

```powershell
cargo build
Set-Location .\arc
bun --no-env-file install --frozen-lockfile
bun --no-env-file run typecheck
bun --no-env-file run lint
```

One `bun.lock` covers both solvers and the package `decision-search`, which
the install also builds. The checks run across the solvers, including the
shared dataset loader and PDF generator. `NUCLEOID_EXECUTABLE`
overrides the repository's `target/debug/nucleoid` executable.
`bun --no-env-file run agentic --print-config` prints the agentic solver's
resolved settings without solving a puzzle. `bun --no-env-file run dataset:pdf`
rebuilds the catalog without calling a model.

Each solver holds all the code it runs, apart from the packages it depends
on. No file in `static/` or `agentic/`
imports from the other solver's directory, and no TypeScript, lint or format
setting or package script of one names a path in the other. The agentic
solver's `src/reporting/run-log.ts` began as a copy, so a change to one
solver does not reach the other. What the solvers share lies outside their
directories: `data/`, `dataset/` with its loader `dataset/dataset.ts`,
`arc.ebnf`, `.env` and the Nucleoid executable. The catalog
`dataset/catalog.ts` is not a solver: it uses the reference solver's terminal
and PDF writers and runs through `static`'s `dataset:pdf` script.

[`decision-search/`](decision-search/README.md) is a package that finds
passages by navigating a hierarchy of documents with a decision model.
`agentic` searches the datasets with it. It is to move to a repository of its
own, so it imports nothing from the solvers and keeps its own lock file and
checks: in its directory, run `npm install --no-workspaces`,
`npm run typecheck`, `npm run lint`, `npm test` and `npm run build`. Its
[tests](decision-search/README.md#tests) cover 100% of its sources, and GitHub
Actions runs them whenever the package changes. Until it moves, it is a member
of the Bun workspace. The solver runs its build, `dist/`, so build it again
after a change to its sources.

[`/arc-improver`](../.claude/skills/arc-improver/SKILL.md) improves the agentic
solver: its loop, its data flow, its validation and its use of Nucleoid. It
takes one cause after another, by default the one that most
[progress records](docs/) name, and gives each to a fresh
[arc-improver](../.claude/agents/arc-improver.agent.md) agent. The agent keeps
the main algorithm that both solvers share and changes no dataset. It measures
its change with paid runs of the same puzzles before and after it, and leaves a
change it keeps uncommitted for review. Type `/arc-improver` to start, or name
an area, puzzles or a finding with it, for example `/arc-improver the loop`.

### Reference solver

The following terminal and pipeline notes describe the reference solver.
It is frozen and only there to be read: nothing in `static/` changes any more,
and the ARC agents never run it on a puzzle.
The implementation in `static/` runs directly on Node.js using
`tsx`, without generating JavaScript files. Primitive values carry inline
`string`, `number`, or `boolean` annotations on parameters, including callback
parameters, on local variables and loop counters, and on the return types of
synchronous functions. Everything else stays inferred: arrays, objects,
destructured bindings, callback results, async return types, and payload
fields whose type is checked at runtime. Runtime guards check values and
shapes, such as non-negative offsets and rectangular rows, without repeating
type checks like `typeof`, `Array.isArray`, or `Number.isSafeInteger`. Sources
declare no interfaces, type aliases, or generics, and the TypeScript check uses
non-strict inference.
Do not add or retain automated ARC tests, including outside this directory. The
package `decision-search/` is the one exception.
Use type checking, linting, builds, and manual/offline evaluation instead.
Keep puzzle datasets, instruction examples, and training/held-out scoring intact.

`static\src\lib\openrouter.ts` calls OpenRouter through the official
`@openrouter/sdk` client with retries turned off, so each generation is
a single request.
It fixes the model to `qwen/qwen4-35b-a3b`, served only by
the `coreweave/bf16` provider without fallbacks, with JSON output requested
through `response_format: { type: "json_object" }`. Every call disables
reasoning with `reasoning: { enabled: false }`, and no setting or request
argument changes the model or turns reasoning on. The legacy `LLM` selector is
no longer needed.

Sampling defaults to `temperature: 0`, `top_k: 1`, `top_p: 1`, and `seed: 42`,
with frequency and presence penalties set to `0`. These settings favor greedy,
repeatable output. Parameter support and reproducibility depend on the model and
provider; a fixed seed does not guarantee identical responses. Repeatability also
requires identical prompts: `llm.generate` currently prepends a random
`control_id`.
See [OpenRouter's sampling parameters](https://openrouter.ai/docs/api/reference/parameters).

Requests disable OpenRouter response caching with `X-OpenRouter-Cache: false`,
which applies even when a preset enables caching, and
`static\src\lib\openrouter.ts` rejects any response whose
`X-OpenRouter-Cache-Status` is `HIT`. This is separate from automatic
prompt/KV caching, which reuses a cached prefix only where a prompt matches
it exactly from its first token. `llm.generate` therefore keeps the random
`control_id` as the first message of every request, so another request's
cached prefix can cover at most the few tokens before that identifier. Each
response is checked for `usage.prompt_tokens_details.cached_tokens`: the model
usage line shows the reported count as `(N cached)`, and the terminal prints a
yellow `⚠` alert to standard error when a response reports cached tokens or
reports no count at all, so an unverified response is never taken as uncached.
See OpenRouter's
[response caching](https://openrouter.ai/docs/guides/features/response-caching)
and [prompt caching](https://openrouter.ai/docs/guides/best-practices/prompt-caching)
documentation for the distinction.

`bun run static` loads the default `puzzle_id` from the workspace
[`arc.config.json`](arc.config.json), which only this solver reads. Pass a
puzzle ID, for example `bun run static 0d3d703e`, to load
`data\training\0d3d703e.json`. This makes live OpenRouter calls; type
checking, linting, and offline inspection do not require model calls.

The fixed pipeline uses the full [instruction library](#instruction-datasets).
Only the agentic solver can limit the examples to the genesis datasets and the
puzzle's own dataset: `bun run agentic 0d3d703e --only-puzzle-dataset`. The
reference CLI still accepts that flag for compatibility but does not filter
the library.

### Parallel local run

Run the agentic solver batch from the repository root with Windows PowerShell 5
or PowerShell 7:

```powershell
powershell -NoProfile -File .\arc\smoke.ps1
```

Use `pwsh` instead of `powershell` for PowerShell 7.

The script starts `3aa6fb7a`, `0ca9ddb6`, `e9afcf9a`, `6fa7a44f`, `d631b094`
and `d037b0a7` concurrently, using the same Bun, Nucleoid runtime, OpenRouter
setup and [settings](agentic/arc.config.json) as
`bun --no-env-file run agentic`. These are live, paid OpenRouter calls.

Each puzzle's standard output and standard error go to separate files in a
new `arc\agentic\logs\batch-*` directory. It also holds the harness's home for
each run and the configuration that names it, because runs at the same time
must not [share a home](agentic/README.md#the-agent). After all runs finish, a
table shows each puzzle's result, exit code, and elapsed seconds. `PASS` means
an [exact match](#9-compare-the-result); `FAIL` means a mismatch or execution
error; `NOT RUN` means the process could not start. A failed puzzle does not
cancel the others.
The script exits with `0` only when all pass, and otherwise exits with `1`.

### Genesis puzzle

`3aa6fb7a` is the genesis puzzle, the training puzzle the solver was originally
built and [benchmarked](#benchmark) on. It has its own
`dataset.3aa6fb7a.json` alongside the four shared genesis datasets, which
every run sends or offers to its model, as described under
[Instruction datasets](#instruction-datasets).

### GitHub Actions reporting

The **ARC Benchmark** workflow in `.github\workflows\arc.yml` runs
manually from the repository's Actions tab. Configure the repository Actions
secret `OPENROUTER_API_KEY` before dispatching it; do not upload an environment
file. The workflow disables environment-file loading. Its `build` job checks
the secret and the puzzle list, then builds the checked-out Nucleoid runtime
once and shares it with one `puzzle` job per entry of `ARC_PUZZLES`, up to 256,
GitHub Actions' matrix limit. Each puzzle job installs ARC dependencies from
the frozen Bun lockfile and runs its puzzle once under its own thirty-minute
limit, within a 35-minute job timeout, with at most `ARC_CONCURRENCY` puzzle
jobs (default `5`) running at a time. Change the workflow-level
`env.ARC_CONCURRENCY` to adjust that limit; no timeout depends on how many
puzzles are listed. These are live, paid OpenRouter solver benchmarks, not
automated ARC tests.

The `version` input picks what runs the listed puzzles: the solver `agentic`,
the default, the solver `static`, or a baseline: [`llm`](benchmark/llm/) asks the
model directly, and [`opencode`](benchmark/opencode/) asks it through OpenCode.
The baselines use no Nucleoid, so their runs skip building it, and `llm` also
skips installing the dependencies. The `conductor` input, **Agent harness** in the form,
picks the [harness](agentic/README.md#conductors) of `agentic`: `opencode`, the
default, `pi` or `qwen-code`. The `loop` input, **Retry loop** in the form, runs
`agentic` `with loop`, the default, or `without loop`, which passes
[`--no-loop`](agentic/README.md#without-the-loop). The `reasoning` input,
**Model reasoning** in the form, is a checkbox and off by default. Ticked, it
passes [`--reasoning`](agentic/README.md#reasoning) to `agentic`, `llm` or `opencode`, so the model works out a
chain of thought before each answer. Each puzzle's job shows it with the rest of
the terminal output once the run has ended. The run's name and the heading of its
table name those that apply. A run of `static` ignores the harness, the loop and
the reasoning, and a run of `llm` or `opencode` ignores the harness and the loop. From the
command line, these start a run of the agentic solver with OpenCode, one with
Pi, one with OpenCode and without the loop, one with OpenCode and reasoning, and
runs of the two baselines without and with reasoning:

```powershell
gh workflow run arc.yml
gh workflow run arc.yml -f conductor=pi
gh workflow run arc.yml -f "loop=without loop"
gh workflow run arc.yml -f reasoning=true
gh workflow run arc.yml -f version=llm
gh workflow run arc.yml -f version=llm -f reasoning=true
gh workflow run arc.yml -f version=opencode
gh workflow run arc.yml -f version=opencode -f reasoning=true
```

The agentic solver allows a run one hour, so the workflow's thirty minutes end
a longer run of it first. When reasoning was
[measured](agentic/README.md#verification), 3 of 12 runs with it on puzzles
without a dataset were still going after thirty minutes. The workflow lists only
annotated puzzles, and in its own run with reasoning the longest took 400 seconds.

After every puzzle job ends, the `report` job publishes a run summary with a
table of each puzzle's result, exit code, and elapsed seconds. `PASS` means an
[exact match](#9-compare-the-result) as the chosen solver compares; `FAIL`
means a nonzero exit from a mismatch, execution error, or timeout. Missing
exit records, such as after a setup failure, report `NOT RUN` instead of
inventing a score. A summary table at the bottom counts the `PASS`, `FAIL`,
and `NOT RUN` puzzles and their total. Puzzle failures do not cancel the other
puzzle jobs, but any failure makes the workflow fail.
The `arc-benchmark` artifact retains solver logs and exit records for seven
days; the per-puzzle `arc-benchmark-<puzzle_id>` artifacts it is merged from
expire after one day. Logs may contain expected held-out grids and must never
feed back into datasets, prompts, or NUC candidates.

Whenever `/arc-dataset` introduces a new dataset, it also adds that puzzle ID
exactly once to the workflow-level `env.ARC_PUZZLES` list, until the list holds
256 puzzles. Later datasets are written all the same, but the workflow does not
run their puzzles. Dataset and agent-configuration changes alone do not dispatch
the workflow. If `/arc-dataset` withdraws a candidate dataset, it also removes
only the reporting entry that its round added.

## Terminal presentation

The terminal uses light and dark grey styling with a small bright green `nuc` wordmark
from [Nucleoid's avatar](https://avatars.githubusercontent.com/u/87045767?s=96&v=4).
The header title is **Nucleoid - Logic Language for World Models 🌱🐋🌍**.
It displays the runtime version reported by the Nucleoid executable's `--version`
option, using the same `NUCLEOID_EXECUTABLE` selection as program execution.
Two blank rows pad the header content above and below.
The header content is centered as one group, with its left inset set to
50% of the unused horizontal space. Its first two rows pair the unboxed
wordmark on the left with the title and `Inspired by Nature` on the right.
After a blank line, the workflow, the runtime version, and grey
`Run time (UTC) <ISO-8601 timestamp>` and `Puzzle <puzzle-id>` lines share the
same text column. The UTC timestamp is captured when the header is rendered.
Narrow terminals use smaller artwork and stack the header when both
columns cannot fit. Artwork is embedded, with
no image downloads during a run. Square corners, straight grey borders, light
grey headings, and dark grey secondary text carry the theme throughout the run.
Warnings and errors retain their semantic colors, and ARC color IDs `0` through
`9` keep their standard grid palette.
Declaration/implementation code and JSON/object-state content use bright white.
If an object state contains a `grid`, the terminal shows it as a colored
matrix with row and column coordinates rather than as nested lists.
Panel frames, titles, and matrix colors retain their existing styling.
Panels expand up to 120 terminal columns, shrinking to fit narrower windows.

Immediately after the header, a puzzle preview shows the training input/output
pairs side by side, with the test input below. Narrow windows wrap complete
pairs onto additional rows; an oversized pair shows its `Input` and `Output`
panels in one box titled `Train <n>`, splitting wide grids into column
sections instead of dropping cells. The opening preview never receives or
displays the expected test output, which appears only in the final
Expected/Result comparison.

Numbered learning/prediction stages, the boxed world model and object states,
and color-coded ARC grids with row/column coordinates keep the run readable.
Milestone steps and panel titles include stage-local subnumbers, such as
`1.1 Defining the world model`, restarting at each stage and run. Repeated
milestones retain the same second number and add a third occurrence number,
such as `1.3.1` and `1.3.2` for figuring out the training pairs. Continued
grid panels keep the same full number. The world model's header includes the
output canvas instead of adding a separate milestone.

The terminal always displays by group and side by side, as the data is
generated. Related panels share one box, one column per panel, each under its
own numbered title, rather than following one another as separate boxes, and
a result appears once, in its group, rather than on its own before a later box
repeats it. A step that works on data its own results do not show opens with
that data, before its model call, and every other box prints as soon as its
last result exists, never held back for a later step or summary. A box for one
instance names the instance once, in a title row above the columns. Each
`Figuring out Train <n>` step opens with the training pair it figures out,
before the model call: one box titled `Train <n>`, as in the puzzle preview,
holds the pair's full `Input` and `Output` matrices side by side, such as
`1.4.1 Input` and `1.5.1 Output` under
`1.3.1 Figuring out Train 1 · Attempt 1`.
The pair's instances then share one box with a row per instance, its
`Input` beside its `Output`, such as `1.6.1 Input` and `1.7.1 Output`;
instance panels use `Input` and `Output` without object-number labels.
Each encoded instance shows its `Input crop`, `Output crop`,
`Implementation` and `Input state` side by side, `1.10.1` through `1.13.1` for
the first one. Each `Figuring out` step and each `Output states` table names
its pair and the attempt it belongs to, such as
`1.14 Train 1 · Output states · Attempt 1`. When a training
attempt fails, for example because a rule throws, a yellow
`⚠ Training attempt <k> failed · <error> · retrying` alert follows outside any
box, and the pair that failed is figured out again under the next attempt, its
steps continuing their numbering. The pairs after it keep that attempt's
number, and a third failure stops the run
with the error's failure box. Each failed attempt is recorded as `REJECTED`
with its `error`, the pair's `input_matrix` and any instances set or
encoded before the failure. The run log lists the records in `attempts`.
Later `instances` prompts, the test input's included, receive the solver's
original `rejected_attempts`, not the log's extra diagnostics. After
the last pair's `Output states` table, a
`Synthesizing training pairs` step precedes the synthesis call. A synthesized
pair keeps one canvas: it starts at its training pair's input size and grows
only when an object, moved one cell right and down and turned a quarter turn,
needs more room, and every synthesized `Input`, like the `canvas_width` and
`canvas_height` of the pair's Nucleoid runs, has its size. Each synthesized
instance's output is then rendered as a test object's is, starting at that
canvas and growing when the object reaches past it, under
its `Rendering the output object · <instance>` step, and the instance shows
as soon as it is generated, before the next one is rendered. An instance that
passes validation shows one box titled `Synthesized <n> · <instance>`, where
`<n>` numbers its synthesized pair: its full-size `Input` and `Output`
matrices side by side, then its `Output state`, such as `1.17.1 Input`,
`1.18.1 Output` and `1.19.1 Output state` for the first one. When validation
rejects the instance, because its `Output state` and the measured placed
output disagree on `x`, `y`, `width`, `height` or `volume`, a red `✗` step
shows instead, such as
`1.20.1 Rejected <instance> · Output state ≠ Placed output · volume 5 ≠ 4`
when the first pair's second instance is rejected, naming each disagreeing
property with the state's value first, followed by one box titled with the
instance that holds the same three panels. Synthesis never retries what
fails. When rendering or validating an instance throws, a yellow
`⚠ Synthesis of <instance> failed · <error> · continuing` alert follows its
step, then one box titled with the instance that holds its `Input` and
`Output state`, and its pair continues without it. When anything else in a
synthesized pair throws, such as a model call that encodes a moved and turned
copy, a rule that throws for one of them in the pair's Nucleoid run, or the
merge, a yellow `⚠ Synthesis from Train <n> failed · <error> · continuing`
alert shows instead of that pair, naming its training pair as the `Train <n>`
box does, and synthesis continues with the next one. As soon as a synthesized
pair's last instance has been validated, rejected or dropped, a pair with at
least one validated instance shows one box titled `Synthesized <n>`: the
pair's full `Input` and `Output` side by side, merged from its validated
instances, such as `1.20.1 Input` and `1.21.1 Output` for the first pair when
none of its instances is rejected. `Matrix.frame` then frames only that
merged `Output` with the defined `output_canvas`, as it frames the predicted
test output: `EXACT` leaves it unchanged, and `FIT` crops it to its objects.
After the last pair, a
`<count> training pairs synthesized` step (`pair` for one) closes the
synthesis. Model token usage remains attached to its active
milestone. Instance-specific steps, and the headers of instance panels shown
on their own, include the instance name.

In the prediction, each attempt opens with a
`2.1 Figuring out the test input · Attempt <k>` step. The `Test input` then
shows in its own box (`2.2 Test input`), and then one box shows the components
that `Matrix.separate` splits it into side by side, `2.3.1 Component`,
`2.3.2 Component`, …, before the model sets each component's instances. A
`<count> objects identified` step (`object` for one) then shows the test
instances' `Input` panels side by side in one box (`2.5.1`, `2.5.2`, …).
Each test object's `Instantiating <instance>` step, such as
`2.8.1`, is followed by one box with its `Input crop`, `Implementation` and
`Input state` side by side, `2.6.1`, `2.7.1` and `2.9.1`; if that
instantiation fails, the crop and implementation still print before the error.
When the rules then fail on the test objects, for example because one throws, a
yellow `⚠ Test attempt <k> failed · <error> · retrying` alert follows and the
test input is figured out again under the next attempt; its steps keep their
numbers, repeated panels continue their occurrence numbers, and a third failure
stops the run with the error's failure box. Test attempts count from 1 and get
their own three tries, whatever the training needed. Each failed test attempt
is recorded like a training one, with the test input and its instances,
after the training's records: every later `prediction.instances` prompt
receives them all as `rejected_attempts`, and the run log lists them in
`attempts`. After the `Test · Output states · Attempt <k>` table, each
object's `Rendering the output object · <instance>` step opens with the
object it renders, before the model call: one box titled with the instance
holds its full-size `Input` beside its `Output state`, such as `2.12.1 Input`
and `2.13.1 Output state · ↗️ 45°` under `2.11.1`. The synthesized instances'
rendering steps in the learning stage show no such box, because each one's own
box, `Synthesized <n>` or its rejection box, shows its input and output state
as soon as it is rendered. Once every object is rendered, a
`Composing <count> output objects` step (`object` for one), `2.14`, shows every
object's full-size `Output` side by side in one box, in the table's order,
such as `2.15.1 Output · ➡️ 90°`.
Each `Output` header there shows the object's output orientation as an arrow
emoji and its degrees, and every input- and output-state header, in both
stages, shows the orientation of the state it displays the same way, such as
`2.9.1 Input state · ⬆️ 0°` under its instance's title row. An orientation
that is not a multiple of 45 degrees shows `🧭` instead of an arrow, and an
object without a numeric `orientation` adds nothing to the header.
Side-by-side boxes use only the width their panels need. When a row does not
fit the window, code and state columns wrap first, down to 40 characters,
keeping any state grid at its full width, and then whole panels move onto
further rows of the same box.
Grid headers and the preview's matrix labels omit the grid's dimensions; its
row and column coordinates show its size.
Wide grids split into column panels rather than dropping cells; inside a
side-by-side box, a grid wider than the window splits into column sections
within its own column, and so does a state's grid if present. The final
comparison shows **Expected** and **Result** side by side in one box, Expected
first, followed by an
exact-match badge in green or a mismatch badge in red, the unchanged difference
score rendered with keycap digit emojis and padded to at least two digits
(`0️⃣0️⃣` for zero, `0️⃣7️⃣` for seven). Larger scores retain every digit.
Elapsed time is prefixed with `⏱️`.
Model token usage stays visible underneath the active step, and failures go to
standard error with a boxed stack trace.

Colors follow the terminal automatically. Set `NO_COLOR=1` for uncolored output;
redirected output is uncolored unless `FORCE_COLOR=1` is set. Styling uses
Node.js's built-in utilities. `string-width` measures terminal display cells,
and `wrap-ansi` wraps long output without breaking colors. In interactive
output, summary boxes pin the right border, and side-by-side boxes every
column rule, to a terminal column instead of relying on font-dependent emoji
widths. Redirected output uses whitespace
padding without cursor commands. Difference scores wrap between whole keycap
emojis, reserving PowerShell's three buffer cells per digit on Windows.
Formatting does not change
prompts, programs, matrices, provider settings, or scoring.

Milestone functions in `static\src\lib\milestone.ts` mark each point in a run
that shows output, such as a stage, a step about to start, or a step's result,
and are the only callers of the `static\src\lib\terminal.ts` renderer.
`static\src\flow.ts` calls every milestone of the learning, synthesis, and
prediction stages itself, before or after the step it marks, so
`static\src\learning.ts`, `static\src\synthesis.ts`,
`static\src\prediction.ts`, and `static\src\object.ts` display nothing.
Elsewhere, only the OpenRouter client shows each model call's usage and cache
alert, and the entry point the failure box.

`milestone.state` displays one `Train <n> · Output states · Attempt <k>` table
for each training pair, once the pair's instances are encoded, and one
`Test · Output states · Attempt <k>` table for the test objects before their
outputs are rendered, where `<k>` is the attempt whose rules ran. The
synthesized pairs get no state table. Each row is an object that `Object[:]`
returns after the declarative rules run, with `id` first and then one column
per property in the order first reported by the runtime. Strings stay quoted,
and a property that an object lacks shows a grey `—`. A `grid` column, when
present, shows each object's grid as a colored matrix with row and column
coordinates. Once a row spans more than one line, rules separate the rows.
Numeric `orientation` values include the same direction emoji and degrees
used by state headers. Present `time` values are prefixed with `⏱️`.

State tables are compact and never split into continued panels. Cells omit
horizontal padding, and column widths share the available space so all
properties stay in one table. Headers and values wrap without truncation,
while an optional `grid` column keeps its full width. Small tables use only
the width their content and title need. When the other columns are down to
their minimum widths and the table still does not fit, the grid splits into
column sections within its cell, down to one column per section. If that cannot
fit a narrow terminal, the single table extends beyond that width rather than
hiding columns.

## Instruction datasets

The synchronous `document()` function in `dataset\dataset.ts` reads every
regular JSON file directly in that directory on each call, independently of
the working directory. Files are sorted by filename; extension matching is
case-insensitive, and `.env` files are excluded. `static` uses this loader
with all datasets. The agentic solver reads the same files through an
[example library](agentic/README.md#examples) of its own.
Passing `true` as the second argument to
`document(puzzle_id, only_puzzle_dataset)` keeps the genesis datasets and
`dataset.<puzzle_id>.json`, the same selection `agentic` offers with
`--only-puzzle-dataset`. Puzzle datasets are recognized by their
eight-digit hexadecimal ARC IDs and matched case-insensitively; every other
file counts as a genesis dataset. For `3aa6fb7a` this selection includes
its own dataset and the four shared genesis datasets. Each file
is minified by removing whitespace between JSON tokens; string contents,
numbers, and key order stay exactly as written. The return value is one JSON
array, with a separate entry per file. New JSON files need no additional
imports or registration in the loader. An unreadable directory or file fails
explicitly. `document()` does not parse the files, so it passes malformed JSON
through. `llm.generate` parses that array for its `few_shot`
message, so a malformed dataset fails the run at its first model call, before
any request, with a JSON syntax error that does not name the file.

The table lists the model calls of `static` and the examples each one gets;
[agentic](agentic/README.md#examples) describes its own. A call gets every
instruction dataset whole unless it passes `llm.generate` a `few_shot`
function, which maps each dataset to what the call shows of it, or `null` or
`false`, which leave the examples out:

| Model call              | Made for                                               | Examples                                                                                                                                 |
| ----------------------- | ------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `learning.define`       | All training pairs                                     | Every dataset, whole                                                                                                                     |
| `learning.instances`    | Each training pair                                     | Every dataset, whole                                                                                                                     |
| `object.orientation`    | Each training object, synthesized copy and test object | For each dataset, a flat list of its objects, each with `matrix`, the silhouette of its cropped input mask, and `orientation`            |
| `object.implementation` | Each training object and synthesized copy              | Each dataset without `declarations`, and of each pair only its `instances`, with all their properties and both instance matrices cropped |
| `object.implementation` | Each test object                                       | None                                                                                                                                     |
| `prediction.instances`  | Each component of the test input                       | None                                                                                                                                     |
| `prediction.render`     | Each synthesized copy and test object                  | None                                                                                                                                     |

Every call but the first two gets the puzzle's own training pairs solved so
far as `current`; once synthesis is done, these include the validated copies.
For `object.orientation`, `current` and `query` have the same form as its
examples. The `current` of `object.implementation` instead keeps the
full-canvas instance matrices and adds the crops as `input_matrix` and
`output_matrix`. `Matrix.crop` and `Matrix.silhouette` are described
[below](#8-visualize-output-instance). The dataset files keep every property
and their full-canvas matrices.

Each annotated puzzle has exactly one `dataset.<puzzle_id>.json`, containing
all its original `train` pairs from `data\training\<puzzle_id>.json` in source
order, followed by all its original `test` pairs in source order. Test pairs
are additional entries at the same level as the training pairs, in the same
`dataset` array with the same structure and no marker. Input and output grids
preserve every original cell, color, position, zero border, and canvas
dimension. `/arc-dataset` infers one rule set from the training pairs and
annotates every pair with it, rather than synthesizing varieties or creating
numbered copies. The exceptions, at the user's request, end with one
synthesized use case after their last pair: an object that their training
pairs do not classify, constructed with `kind=unknown` and annotated by the
same rules. At the user's request, an unknown object is not drawn: its output
instance is empty, unless the dataset's own logic for unknown objects says
otherwise. In `dataset.27a28665.json`, whose kinds are block shapes, the use
case is a block whose shape none of its pairs shows. Its implementation names
no kind, because that dataset's rules select every block's kind from three
counts of its cells: no selection fits the block, so it stays `unknown`, and
the dataset's own `unknown` case gives its point color 0 and no cell, as its
paragraph below describes.
The rules of `dataset.0ca9ddb6.json`, `dataset.c8f0f002.json`, and
`dataset.0d3d703e.json` compare an object's own color with the colors of
their training pairs, so an object whose color is not one of those colors is
unknown: each of their use cases holds an object of a training shape in a
color that none of the dataset's pairs shows. Each of the three ends its rules
with `if $Object.kind is unknown:` and the body `$Object.volume is 0`, so that
object keeps its position, box, and color but no cell, as
`dataset.25d8a9c8.json` empties a cleared row, and its output mask and the use
case's output are empty. `dataset.b1948b0a.json` compares colors as well, to
select each object's kind, and ends its rules the same way.
`dataset.d511f180.json`, `dataset.a79310a0.json`, `dataset.3618c87e.json` and
`dataset.d4469b4b.json` do so too, and the last rule of each holds for every
object of none of that dataset's kinds. `dataset.f76d97a5.json` also selects its
kinds by color, and its last rule holds for every object but its figure, the
ground included. `dataset.d90796e8.json` compares colors to find the cells that
react with each other, and a cell of any other color stays, so none of its
objects is unknown. `dataset.77fdfe62.json` selects its kinds by color too, and
an object that has neither the color of its picture nor that of its lines is a
corner cell, so there none is unknown either. `dataset.dc1df850.json` selects
its kinds by color as well, and a cell of any color but 2 stays, so none of its
objects is unknown either. `dataset.75b8110e.json` takes the layer of a picture
from its color, and its validation rule refuses a picture in a color without a
layer. `dataset.3428a4f5.json` selects its kinds by color as well, and an object
of any color but 4 is a picture, so none of its objects is unknown either. None
of these eleven datasets has a use case, which a dataset gets only at
the user's request. The rules of every other puzzle dataset compare no object's
color with a training color, and of those only `dataset.27a28665.json` has a use
case.
`document()` includes a puzzle's own dataset in that puzzle's
runs, so a run of a puzzle that has a dataset receives its expected test
output in the few-shot context. That is intended: the datasets are being
prepared as few-shot examples, and these runs are not yet held-out tests.

The genesis datasets are `dataset.core.json`, `dataset.extension.json`,
`dataset.curve.json`, and `dataset.line.json`. They are the shared examples of
the genesis puzzle `3aa6fb7a`, separate from `dataset.3aa6fb7a.json`. Every run
of `static` sends them to the model. `agentic` offers them, with or without
`--only-puzzle-dataset`, for its agent to read on demand. Their pairs are
synthesized varieties of corners, curves, and lines rather than original
training or test pairs, so they contain no test pair. The fourth and fifth
pairs of each lie on the genesis puzzle's 7 by 7 canvas, annotated with that
dataset's own declarations. The fourth holds a single object: a color-9 corner at
orientation 135 with its outside color-4 marker (`dataset.core.json`), a
color-4 corner at orientation 45 with its inside color-7 marker
(`dataset.extension.json`), a color-9 point with its color-2 rim below
(`dataset.curve.json`), and a vertical line that extends down from its top
endpoint (`dataset.line.json`). The fifth holds two objects: color-9 corners
at orientations 45 and 315 with their outside color-4 markers, color-4
corners at orientations 225 and 135 with their inside color-7 markers, a
color-9 point with its color-2 rim below and a color-4 point with its color-8
rim above, and a vertical line that extends up from its bottom endpoint with
a horizontal line that extends left from its right endpoint.
The rules of `dataset.core.json`, `dataset.extension.json`, and
`dataset.curve.json` compare an object's colors with the colors of their
pairs, so each of the three ends with a sixth pair on the same canvas, its use
case, as the puzzle datasets above do: a color-3 corner at orientation 135, a
color-3 corner at orientation 45, and a color-3 point, each the shape of its
dataset's fourth pair in a color that none of its pairs shows, constructed
with `kind=unknown`. An unknown object is not drawn, so each of the three ends
its rules with `if $Object.kind is unknown:` and the body
`$Object.volume is 0`: the object keeps its position, box, and colors but no
cell, and its output mask and the pair's 7 by 7 output are empty. The rules of
`dataset.line.json` compare orientations, not colors, so it has no use case.
Each genesis class takes the optional `kind` first, then the standard entries
`x`, `y`, `width`, `height`, `orientation`, and `volume`, then its descriptive
properties. Every implementation passes its object's kind first as a bare
word: `kind=l6747` for a corner, `kind=l7544` for a point, `kind=l8001` for
a line, or `kind=unknown` for the object of a use case. The class default
`kind: str = 'default'` names no geometry and applies to no pair.
Every transformation rule applies to one kind: its `if` opens
with `$Object.kind is` and that kind, joined to its other conditions with `and`, as
in `if $Object.kind is l7544 and $Object.vertex_color is 4:`, and the line's volume
rule sits under `if $Object.kind is l8001:`. No rule assigns `kind`, so every
object keeps its input kind in its output. No genesis rule reads other
objects. A valid object of any other kind, such as `default` or an invented
one, matches no transformation and keeps its input state. A rule that grows
a shape computes its new size from its first values: a core corner
grows from 2 by 2 to 3 by 3 with its outside marker, and its origin moves one
column left when it points west, at orientation 225 or 315, and one row up
when it points north, at orientation 45 or 315; a curve point grows from
1 by 1 to 3 by 2 with its rim; and a line of 3 or 4 cells grows by one cell,
one column wider when horizontal and one row taller when vertical. An
extension corner keeps its 3 by 3 size, because its inside marker fills a
cell of its own box. The core and extension markers each add one cell with
`$Object.volume is $Object.volume@first + 1`, and the curve rim adds two with
`$Object.volume is $Object.volume@first + 2`, in the same branches; a line, a box
one cell thick that its cells fill, takes
`$Object.volume is $Object.width * $Object.height` in one rule of its own, under
`if $Object.kind is l8001:`. Each drawn genesis object's output state gives
its bounding-box origin in `x` and `y`, its size in `width` and `height`,
and its number of nonzero cells in `volume`. A line points toward its
color-8 endpoint: its orientation is 270, 90, 0, or 180 when the endpoint
is on the left, on the right, at the top, or at the bottom. It keeps that
orientation as it grows away from the endpoint. A curve point starts as a
single cell at orientation 0. Its rim makes a V that points toward the
point, its vertex: the color-4 rule
sets `$Object.orientation is 180`, because its color-8 arms go up and the V points
down, while a color-9 point keeps 0, because its color-2 arms go down and the
V points up. The genesis rules match kinds, categorical colors, and
orientations with `is`, the spelling of `==` that
[NUC 86](../docs/nuc-0086.md) adds, as in the line header
`if $Object.kind is l8001 and $Object.orientation is 270:`, and the line rules
assign bare words with `is`, as in `$Object.extension_direction is right`.

No genesis dataset has a validation rule. Each object's kind already names
its geometry, a corner, a point or a line, and no genesis rule assumes more
about an object than its kind says, so a check of its width, height or
volume would only restate the kind. The paragraphs on validation rules below
say when a dataset has one.

Instance `implementation` snippets use named constructor arguments whose names
match the parameters in their class declarations. The canvas size is not one
of them: the solver declares `canvas_width` and `canvas_height` at the start of
every program it runs, as
[Initialize Nucleoid session](#2-initialize-nucleoid-session) describes, so
rules read it from those variables. Native snapshots are captured the same
way, with the pair's `input_matrix` size declared first. For `input_value`,
run the class and one implementation without the rules. For `output_value`,
run the class, all declarations and all implementations of the pair, then
read each object by its ID from `Object[:]`.

The pair matrices and full-size instance masks hold the cells. No class,
implementation, rule or native state carries a `grid` field or a copy of
the pixel matrix under another name. In the input state, `x` and `y`
locate the mask's nonzero bounding box, `width` and `height`
give its column and row counts, and `volume` counts its nonzero cells.
An object without a cell, as in `dataset.6f8cd79b.json`, has no such box, so
all five numbers are 0.
Some transformations also need a flat list of colors (`parts` or `ring_colors`),
coordinate pairs (`points`, `holes` or `joints`), one such pair (`crossing`) or
places with a color each (`marks`). These are descriptive properties, not pixel
matrices. So are the three counts of a block's cells in `dataset.27a28665.json`,
`center_volume`, `corner_volume` and `square_volume`, the two counts of a band
in `dataset.746b3537.json`, `color_count` and `piece_count`, the count of
squares in a figure of `dataset.239be575.json`, `square_count`, and that of the
cells in the middle of a tile of `dataset.995c5fa3.json`, `center_volume`, from
which their rules select the kind, as the paragraphs on kinds below describe. In
[the dataset grammar](arc.ebnf), a list literal in a constructor argument may
hold a single item, as the `joints` of the first piece of every chain in
`dataset.234bbc79.json`, or none, as the `holes` of the wall in
`dataset.f2829549.json`.

This paragraph holds for thirty-five of the 115 datasets; the next ones describe
`dataset.27a28665.json`, `dataset.746b3537.json`, `dataset.b1948b0a.json`,
`dataset.4c4377d9.json`, `dataset.49d1d64f.json`, `dataset.d511f180.json`,
`dataset.88a62173.json`, `dataset.9dfd6313.json`, `dataset.a79310a0.json`,
`dataset.d23f8c26.json`, `dataset.f76d97a5.json`, `dataset.3618c87e.json`,
`dataset.d4469b4b.json`, `dataset.662c240a.json`, `dataset.f2829549.json`,
`dataset.6f8cd79b.json`, `dataset.67385a82.json`, `dataset.7b7f7511.json`,
`dataset.a416b8f3.json`, `dataset.94f9d214.json`, `dataset.8e5a5113.json`,
`dataset.234bbc79.json`, `dataset.bc1d5164.json`, `dataset.1b2d62fb.json`,
`dataset.46442a0e.json`, `dataset.8d5021e8.json`, `dataset.62c24649.json`,
`dataset.7fe24cdd.json`, `dataset.d13f3404.json`, `dataset.bdad9b1f.json`,
`dataset.1e0a9b12.json`, `dataset.67e8384a.json`, `dataset.6430c8c4.json`,
`dataset.99b1bc43.json`, `dataset.ce4f8723.json`, `dataset.93b581b8.json`,
`dataset.99fa7670.json`, `dataset.bd4472b8.json`, `dataset.f25ffba3.json`,
`dataset.a3df8b1e.json`, `dataset.e179c5f4.json`, `dataset.239be575.json`,
`dataset.d406998b.json`, `dataset.ba26e723.json`, `dataset.a87f7484.json`,
`dataset.2dee498d.json`, `dataset.3af2c5a8.json`, `dataset.f9012d9b.json`,
`dataset.a740d043.json`, `dataset.ea786f4a.json`, `dataset.aabf363d.json`,
`dataset.68b16354.json`, `dataset.d90796e8.json`, `dataset.67a3c6ac.json`,
`dataset.b8cdaf2b.json`, `dataset.05269061.json`, `dataset.ff28f65a.json`,
`dataset.496994bd.json`, `dataset.bbc9ae5d.json`, `dataset.7447852a.json`,
`dataset.760b3cac.json`, `dataset.29c11459.json`, `dataset.db3e9e38.json`,
`dataset.995c5fa3.json`, `dataset.cf98881b.json`, `dataset.3ac3eb23.json`,
`dataset.c59eb873.json`, `dataset.77fdfe62.json`, `dataset.a5f85a15.json`,
`dataset.dc1df850.json`, `dataset.67a423a3.json`, `dataset.54d82841.json`,
`dataset.10fcaaa3.json`, `dataset.bda2d7a6.json`, `dataset.cbded52d.json`,
`dataset.75b8110e.json`, `dataset.3428a4f5.json`, `dataset.beb8660c.json`,
`dataset.d10ecb37.json` and `dataset.a65b410d.json`, whose rules select the
kind.
Every class takes `kind: str = 'default'` first. The constructor starts with
`this.kind is kind`, then assigns `x`, `y`, `width`, `height`, `orientation`,
`volume` and any descriptive properties in parameter order. The default names
no geometry. Every implementation passes its object's kind first, such as
`kind=l9100`, or
`kind=unknown` for the object of a use case, so no pair's object takes the
default. Each transformation starts with a kind guard
such as `if $Object.kind is l9100:`. Other conditions join the kind test
with `and`. No rule assigns `kind`, and an `if` body never
holds a `$Object.kind is ...` statement, so every object keeps its input kind in
its output, and each kind guard reads the live kind. Rules that share a guard
sit in one `if` block because a class-level `if` replaces an earlier one with
the same condition text, and the statements of a block run in order. A valid
object of any other kind, such as `default` or an invented one, keeps its
input state, while every dataset with a use case also has a case for the kind
`unknown`, which leaves such an object no cell. Nucleoid lets a default
precede required parameters such as `x`, and every implementation names its
arguments. A kind acts as a child class that the implementation assigns once
and the rules only read. The property was called `tag` until 24-Nov-2026.

A code such as `l9100`, an `l` and four digits, is a kind's name in the files
only. The agent of `agentic` gets a random name of the same form in its
place, another one for each dataset and in every run, as
[Kind names](agentic/README.md#kind-names) describes. `static` sends the codes
as the files have them.

In `dataset.27a28665.json` the rules select the kind, since 24-Dec-2026. The
user asked that the model say what an object has and that Nucleoid decide
what the object is, and this dataset was the first in that form.
The class takes no `kind`, so no implementation names one
and no input state holds one. The declarations open with the fallback
`$Object.kind is unknown`, and one selection for each kind follows, which
reads the three counts of the block's cells:

```nuc
if $Object.center_volume is 1 and $Object.corner_volume is 4 and $Object.square_volume is 0:
    $Object.kind is l2404
```

A class-level rule that assigns a property overrides an earlier rule for it
wherever its own condition holds, so a block whose counts fit a selection
takes that kind, and every other block keeps `unknown`. The fallback
therefore comes first: after the selections it would leave every block
`unknown`. The selections name different counts, so at most one fits a block,
and their order among themselves changes nothing. Each output state carries
the kind that the rules selected, and the cases that give a kind its code
read that live kind; anchored with `@first` they would read the fallback's
`unknown`. A kind that an implementation names anyway is overwritten by the
rules. A wrong count is not refused: it selects another kind or none, as the
paragraph on the dataset's kind validation below describes.

`dataset.746b3537.json` followed on the same day, at the user's request. Its
class takes no `kind` either and asks two things that the solver does not
measure: how many colors an object has, `color_count`, and in how many pieces
its cells lie, `piece_count`. Every object of its pairs is a band, so one
statement selects the one kind:

```nuc
$Object.kind is l9100 if $Object.color_count is 1 and $Object.piece_count is 1 else unknown
```

With a single kind, the selection and the fallback are the two branches of one
conditional value. Neither has to come first, so the dataset's rules give the
same states in every order, where those of `dataset.27a28665.json` depend on
the fallback's place.

`dataset.b1948b0a.json`, of 25-Dec-2026, selects its kinds by rule from the
start. The user asked that an object's properties decide its kind and that
validation rules follow, so its declarations decide the kind, validate it, and
then transform the object by it. Each of its pairs holds two sorts of object, a
region that the output repaints and one that it keeps. Only their color tells
them apart, so the class asks for it, and after the fallback one selection for
each kind reads it:

```nuc
if $Object.color@first is 6:
    $Object.kind is l3397
```

The selection reads `color` with `@first` because the transformation rewrites
it. The case that takes the cells of an `unknown` region has to follow both
selections: every region is `unknown` until a selection has run, and a
class-level `if` keeps its effect when its condition later turns false.

`dataset.4c4377d9.json`, of 26-Dec-2026, follows the same order and asks for
nothing beyond the standard entries. Every object of its pairs is a solid block,
so one conditional value holds the block's volume against its box:

```nuc
$Object.kind is l9100 if $Object.volume@first is $Object.width * $Object.height@first else unknown
```

The solver measures all three numbers, and a single wrong one also leaves the
block `unknown`. The rule reads the volume and the height with `@first` because
the transformation doubles them.

`dataset.49d1d64f.json`, of the same day, asks for nothing more either. Its
output repeats the edges of a picture that fills the grid, so its kind rule
wants at least as many cells as lie on the edges of the picture's box, four
fewer than the box's perimeter, which a rule of its own derives:

```nuc
$Object.perimeter is 2 * ($Object.width@first + $Object.height@first)
$Object.kind is l9100 if $Object.volume@first >= $Object.perimeter - 4 else unknown
```

It does not ask for a filled box because one training picture has an empty
center. A volume that is too small, or a width or a height that is too large,
leaves the picture `unknown`; a number that is wrong the other way passes the
rule, and only the solver's measurement refuses it. The transformation reads
the perimeter again, because the repeated edges have one cell for each cell side
of it.

`dataset.d511f180.json`, of the same day, selects two kinds by color, as
`dataset.b1948b0a.json` does, but in one statement, as the datasets with a
single kind do. In its outputs the colors 5 and 8 trade places and every other
color stays:

```nuc
$Object.kind is l3397 if [5, 8].includes($Object.color@first) else l9389 if $Object.color@first > 0 else unknown
```

The conditions are tried from left to right, so the second one stands for every
other color without a list of them. Written as a fallback with one selection for
each kind, the rules would depend on their order: the wider selection fits the
colors 5 and 8 too, and with the recoloring declared ahead of the selections,
each recolored region ended as one that stays. The one statement gives the same
states in every order.

`dataset.88a62173.json`, of 27-Dec-2026, is one of the six whose selection reads
the other objects, beside `dataset.7b7f7511.json`, `dataset.a87f7484.json`,
`dataset.2dee498d.json`, `dataset.a740d043.json` and `dataset.d90796e8.json`.
Each input of `dataset.88a62173.json` shows four figures, three alike and one
unlike them, and the output is that one. Nothing in a figure by itself says
which of the two it is, so the statement counts the figures that look like it,
itself included:

```nuc
$Object.kind is l5747 if exactly 1 figure in Object: figure.volume@first is $Object.volume@first and figure.orientation is $Object.orientation else l4098
```

`l5747` is the odd figure, which matches only itself, and `l4098` a repeated
one. The two branches cover every figure, so this dataset has no `unknown`. The
volumes are read with `@first` because another rule takes the cells of the
repeated figures: with live volumes, the first figure would count as odd again
as soon as its doubles have lost theirs. The statement gives the same kinds in
every order of the rules and of the figures.

`dataset.9dfd6313.json`, of the same day, selects two kinds by their geometry.
Each of its inputs shows a gray line on the main diagonal and small figures of
one color below it, and the output mirrors the figures over the line. One
statement holds an object's volume against its box:

```nuc
$Object.kind is l9100 if $Object.volume@first is $Object.width * $Object.height else l8001 if $Object.volume@first is $Object.width and $Object.width is $Object.height else unknown
```

`l9100` is a figure, whose cells fill its box, and `l8001` is the line, which
has as many cells as its box has rows and columns. Of all objects whose cells
touch, only a diagonal line has that many. A single cell fits both conditions,
so the figures are tested first. The solver measures all three numbers. A wrong
one leaves a figure `unknown` or makes it a line beside the diagonal, which the
dataset's validation rule refuses, and it leaves the line `unknown` unless it
gives the line the box of a bar, one row or one column. The volume is read with
`@first` because another rule takes the cells of an `unknown` object. The
statement gives the same kinds in every order of the rules and of the objects.

`dataset.a79310a0.json`, of the same day, selects its one kind by color. Each of
its inputs shows one figure of color 8, and the output shows it one row lower in
color 2:

```nuc
$Object.kind is l9100 if $Object.color@first is 8 else unknown
```

The training figures, a square, a single cell and a bar, also fill their boxes.
A rule that asked for that as well would leave a figure `unknown` whenever its
volume, its width or its height alone is wrong. But neither the step nor the new
color needs a filled box, and of the 511 figures that a 3 by 3 area can hold,
such a rule would draw 36. The solver measures those three numbers itself. The
color is read with `@first` because the transformation rewrites it, and the
rules give the same states in every order.

`dataset.d23f8c26.json`, of the same day, selects two kinds by their place. Each
of its outputs keeps the middle column of the input and clears both sides of it.
One statement asks first whether the middle column is missing from an object's
columns, and then whether it is the only one:

```nuc
$Object.kind is l3142 if (canvas_width - 1) / 2 not in $Object.x..<$Object.x + $Object.width else l9389 if $Object.width is 1 else unknown
```

`l3142` is a side, and `l9389`, the region that stays, is the middle column. An
object that reaches across the middle column is neither, so it stays `unknown`.
The range of [NUC 148](../docs/nuc-0148.md) lists the object's columns, and the
membership test of [NUC 97](../docs/nuc-0097.md) looks for the middle one among
them, so the statement names it once. The solver measures `x` and `width`, and
the statement reads both live because no rule changes them. It gives the same
kinds in every order of the rules and of the objects.

`dataset.f76d97a5.json`, of the same day, selects two kinds by color. Each of
its inputs shows a gray figure on a ground of one other color, and the output
shows the figure alone, in the color of its ground:

```nuc
$Object.kind is l3397 if $Object.color@first is 5 else l3652 if $Object.color@first > 0 else unknown
```

`l3397`, the region that is repainted, is the figure, and `l3652` is the ground.
As in `dataset.d511f180.json`, the second condition stands for every other color
without a list of them. Each training pair has a ground of another color, so no
rule can name the figure's new color. The figure takes it from the object of the
other kind:

```nuc
$Object.color is (the ground in Object: ground.kind is l3652).color
```

`the` of [NUC 198](../docs/nuc-0198.md) gives the one object that fits, and
`null` when none or more than one does. The kind is read from `color` with
`@first` because the transformation rewrites it, and the rules give the same
states in every order.

`dataset.3618c87e.json`, of the same day, selects two kinds by color as well.
Each of its inputs shows a gray ground with posts on it and a blue cap on each
post. In the output every cap has fallen through its post to the bottom row,
where it takes the place of a gray cell:

```nuc
$Object.kind is l7544 if $Object.color is 1 else l2425 if $Object.color is 5 else unknown
```

`l7544` is a cap, a single point, and `l2425` is the ground with its posts. The
statement names both colors because every training pair shows the same two, so
an object of a third color stays `unknown`, and it reads the color live because
no rule changes it. The ground gives up one cell to each cap, so its rule counts
the objects of the other kind:

```nuc
$Object.volume is $Object.volume@first - (count cap in Object: cap.kind is l7544)
```

`count` of [NUC 235](../docs/nuc-0235.md) gives the number of objects that fit.
It stands in parentheses because a comparison with `is` inside an assigned value
needs them. The rules give the same states in every order.

`dataset.d4469b4b.json`, of the same day, selects three kinds by color. Each of
its inputs shows a loose pattern of one color, and the output is a small gray
figure that the color stands for:

```nuc
$Object.kind is l1707 if $Object.color@first is 1 else l6924 if $Object.color@first is 2 else l6747 if $Object.color@first is 3 else unknown
```

Here a kind names the figure that a pattern becomes: `l1707` is the orthogonal
cross, `l6924` a T, and `l6747` a corner. The pattern's own form names nothing:
three training patterns have nine cells each, and they become the three
different figures. The statement names three colors because the pairs show no
others, so a pattern of a fourth color stays `unknown`. The two cases that
follow do not list the kinds again. One draws the figure of every pattern that
has one, whichever it is, and the other holds for a pattern that has none:

```nuc
if $Object.kind is unknown or $Object.kind is null:
    $Object.volume is 0
```

`null` is the kind of a pattern whose implementation leaves the color out. The
color is read with `@first` because the transformation rewrites it, and the
rules give the same states in every order.

`dataset.662c240a.json`, of the same day, selects two kinds by the pattern of a
tile. Each of its inputs is a stack of three square tiles, each filled with two
colors. The output is the odd tile, the one that is not its own mirror image
over the main diagonal, which runs from the top left to the bottom right:

```nuc
$Object.kind is unknown if $Object.width is not $Object.height or $Object.volume@first is not $Object.width * $Object.height else l3075 if all point in $Object.points: $Object.points.includes([point[1], point[0]]) else l1360
```

`l3075` is a tile that is its own mirror image, and `l1360` one that is not. The
first condition leaves an object that is not a filled square `unknown`, because
only a square lands on itself when it is mirrored over its diagonal. The solver
measures the three numbers that this condition reads, but they are the same for
every tile, so each tile also lists its `points`, the places of the cells in its
rarer color. The mirror image of the place `[column, row]` is `[row, column]`,
and in a tile that is its own mirror image each point finds that partner among
the points. `all` of [NUC 62](../docs/nuc-0062.md) asks this of every point. The
volume is read with `@first` because another rule takes the cells of the tiles
that are not drawn, and the rules give the same states in every order.

`dataset.f2829549.json`, of the same day, selects two kinds by how much of the
grid an object accounts for. Each of its inputs shows two panels of one size on
either side of a wall, with an orange figure in the left one and a gray figure
in the right one. The output is one panel, green wherever both figures leave
their panel empty:

```nuc
$Object.kind is l9100 if $Object.volume@first + $Object.holes.length is (canvas_width - 1) / 2 * canvas_height else l8001 if $Object.width@first is 1 and $Object.volume@first is canvas_height else unknown
```

`l9100` is a figure, and `l8001` is the wall, a line from the top edge to the
bottom edge. The output is made of empty cells, which no measured number names,
so each figure also lists its `holes`, the cells of its panel that it leaves
empty. The solver does not measure that list, but the statement holds its length
against the volume, which the solver does measure: the cells and the holes of a
figure fill one panel. A hole too many or too few, or a wrong volume, leaves a
figure `unknown`, and the dataset's validation rule refuses it. The figures are
tested first because a figure that is one straight column would otherwise pass
as the wall. The volume and the width are read with `@first` because the
transformation rewrites both, and the rules give the same states in every order.

`dataset.6f8cd79b.json`, of the same day, selects its one kind by a volume of 0.
Each of its inputs is an empty grid, and the output draws a frame of color 8
along the four edges of that grid:

```nuc
$Object.kind is l4768 if $Object.volume@first is 0 else unknown
```

`l4768` is an object without a cell. No other dataset has one: in all of their
pairs, every object starts with cells of its input. Such an object has no box
either, so its volume is the only measured number that says anything about it,
and nothing in the input gives it a place or a size. The transformation takes
both from the canvas. The volume is read with `@first` because the
transformation gives the object the cells of its frame, and the rules give the
same states in every order.

`dataset.67385a82.json`, of the same day, selects two kinds by how many cells a
figure has. Each of its inputs shows a few figures of color 3, and the output
repaints those of three cells or more in color 8:

```nuc
$Object.kind is unknown if $Object.volume < $Object.width + $Object.height - 1 else l3397 if $Object.volume >= 3 else l9389
```

`l3397` is a figure that is repainted, and `l9389` one that stays. The number of
cells says how large a figure is only when the object is one whole figure. So
the first condition leaves an object `unknown` whose cells are too few to hold
together: cells that touch edge to edge and reach all four edges of their box
number at least its width and its height together, less one. The dataset's
validation rule refuses such an object. The solver measures all three numbers,
and the statement reads them live because no rule changes them. The rules give
the same states in every order.

`dataset.7b7f7511.json`, of the same day, selects two kinds by comparing an
object with the others, as `dataset.88a62173.json` does. Each of its inputs
shows one tile twice, side by side or one above the other, and the output shows
it once:

```nuc
$Object.kind is l9389 if exactly 1 twin in Object: twin.parts is $Object.parts and twin.x + twin.y > $Object.x + $Object.y else l4098 if exactly 1 twin in Object: twin.parts is $Object.parts and twin.x + twin.y < $Object.x + $Object.y else unknown
```

`l9389`, the region that stays, is a tile with exactly one twin farther from the
grid's top-left corner, and `l4098`, a repeated figure, one with exactly one
twin nearer to it. Twins have the same `parts`, the colors of a tile's cells in
reading order. An object without exactly one twin, such as the whole grid
described as one object, stays `unknown`, and the dataset's validation rule
refuses it. `exactly` of [NUC 176](../docs/nuc-0176.md) counts the twins. The
solver measures `x` and `y` but not `parts`, so there the two tiles check each
other: a mistake in one list leaves both `unknown`. The statement reads all
three live because no rule changes them, and the rules give the same states in
every order.

`dataset.a416b8f3.json`, of the same day, selects its one kind by the column in
which an object ends. Each of its inputs shows one picture of several colors,
and the output shows the whole grid twice, side by side:

```nuc
$Object.kind is l9100 if canvas_width >= $Object.x + $Object.width@first else unknown
```

`l9100` is an object that ends on its canvas. The repetition needs no more than
that: it sets a second picture one canvas width to the right of the first, and
two such pictures share no cell. The solver measures both numbers, so no object
with the right ones breaks the condition. That is intended. The rules repeat the
whole picture and any part of it alike, and a narrower condition would only
leave objects undrawn that they repeat correctly. The training pictures are all
as wide as their canvas, and each is one piece. But a rule that asked for the
first would not draw a picture beside an empty column, and a rule that asked for
the second, as `dataset.67385a82.json` does, would not draw a region of one
color whose cells touch only at their corners. A wrong number can still break
the condition: every training picture starts in the first column and ends in the
last, so any larger `x` or width leaves it `unknown`. The width is read with
`@first` because the transformation widens the picture, and the rules give the
same states in every order.

`dataset.94f9d214.json`, of the same day, selects its one kind by how much of
the grid an object accounts for, as `dataset.f2829549.json` does. Each of its
inputs shows a green figure in the upper half of the grid and a blue one in the
lower half, without a wall between them. The output is one half, red wherever
both figures leave their half empty:

```nuc
$Object.kind is l9100 if $Object.volume@first + $Object.holes.length is canvas_width * canvas_height / 2 else unknown
```

`l9100` is a figure, as in `dataset.f2829549.json`. Its cells and its `holes`,
the cells of its half that it leaves empty, together make up half of the grid.
The solver does not measure the list, but the statement holds its length against
the volume, which the solver does measure. A hole too many or too few, a wrong
volume, or both figures described as one object leaves an object `unknown`, and
the dataset's validation rule refuses it. The volume is read with `@first`
because the transformation rewrites it, and the rules give the same states in
every order.

`dataset.8e5a5113.json`, of the same day, selects two kinds by an object's place
and box. Each of its inputs shows three square panels side by side with a wall
between them, and a picture in the first panel. The output shows the picture in
every panel, turned by another quarter turn from each panel to the next:

```nuc
$Object.kind is l9100 if $Object.x is 0 and $Object.width@first is canvas_height and $Object.height is canvas_height else l8001 if $Object.x % (canvas_height + 1) is canvas_height and $Object.width@first is 1 and $Object.volume@first is canvas_height else unknown
```

`l9100` is the picture, whose box is the first panel, a square as high as the
canvas. `l8001` is a wall, a line from the top edge to the bottom edge as in
`dataset.f2829549.json`. Its width and its volume alone do not tell a wall,
because the first column of the second training picture is of one color and has
both of these numbers. So the statement also asks for the wall's place, the
column after a panel, which is the last of every `canvas_height + 1` columns. It
does not ask for a picture that fills its box, as all training pictures do,
because the rules repeat a picture with blank cells just as well. The solver
measures all four numbers that the statement reads. The width and the volume are
read with `@first` because the transformation rewrites both, and the rules give
the same states in every order.

`dataset.234bbc79.json`, of the same day, selects its one kind by where an
object has its gray cells. Each of its inputs shows a chain of small pieces that
came apart, with a gray cell at every end that faces another piece, and the
output closes the chain:

```nuc
$Object.kind is l9100 if all joint in $Object.joints: [$Object.x@first, $Object.x@first + $Object.width - 1].includes(joint[0]) and joint[1] >= $Object.y@first and joint[1] < $Object.y@first + $Object.height else unknown
```

`l9100` is a piece. The output joins the pieces at their gray cells, which no
measured number names, so each piece lists the places of its own as `joints`.
The solver does not measure that list, but the statement holds each joint
against the piece's box, which the solver does measure: a joint lies in the
first or the last column of the box and in one of its rows. Two pieces described
as one object have joints between those columns, so they stay `unknown`, and the
dataset's validation rule refuses them, as it does a piece whose joints are
counted from 1. An object without joints passes the statement, because `all`
holds for an empty list, so the validation rule also counts them. The place is
read with `@first` because the transformation moves the piece, and the rules
give the same states in every order.

`dataset.bc1d5164.json`, of the same day, selects its one kind by place, as
`dataset.d23f8c26.json` does. Each of its inputs shows small figures in the
corners of the grid, around an empty middle row and an empty middle column. The
output closes the grid up to 3 by 3, with every figure still in its corner:

```nuc
$Object.kind is l9100 if (canvas_width - 1) / 2 not in $Object.x@first..<$Object.x@first + $Object.width and (canvas_height - 1) / 2 not in $Object.y@first..<$Object.y@first + $Object.height else unknown
```

`l9100` is a figure that lies in one corner. It moves with that corner, so the
rules have to know on which side of the middle it lies. An object that takes in
the middle row or the middle column, such as two figures described as one, has
no such side. It stays `unknown`, and the dataset's validation rule refuses it.
The statement asks for no more than that. Every training figure also reaches
both edges of its corner, but a figure that does not would move in the same way,
and so would a part of one. The solver measures all four numbers that the
statement reads. The place is read with `@first` because the transformation
changes it: the lower figures move into the middle row of the input. The rules
give the same states in every order.

`dataset.1b2d62fb.json`, of the same day, selects two kinds by how much of the
grid an object accounts for. Each of its inputs shows two panels of one size on
either side of a wall, with a figure of color 9 in each. The output is one
panel, with color 8 wherever both figures leave their panel empty. Its grids are
built like those of `dataset.f2829549.json`, so its statement is the one shown
there, word for word: `l9100` is a figure, whose cells and `holes` fill one
panel, and `l8001` is the wall, a line from the top edge to the bottom edge. The
statement counts the holes and does not read their places. So it holds here as
well, although this dataset counts the places from the corner of the grid and
the other one from the corner of a panel. The color would also tell a figure
from the wall, but it says nothing about the holes that the transformation
reads. A hole too many or too few, or a wrong volume, leaves a figure `unknown`,
and the dataset's validation rule refuses it. The rules give the same states in
every order.

`dataset.46442a0e.json`, of the same day, selects its one kind by place, as
`dataset.a416b8f3.json` does. Each of its inputs shows one square picture that
fills the grid, and the output shows it four times around the grid's
bottom-right corner, turned by another quarter turn from each place to the next:

```nuc
$Object.kind is l9100 if canvas_width >= $Object.x@first + $Object.width@first and canvas_height >= $Object.y@first + $Object.height@first else unknown
```

`l9100` is an object that ends on its canvas. The turn needs no more than that:
such an object lies above and to the left of the corner, so each of its four
copies keeps to a quarter of its own, and they share no cell. Asking for a
square that fills the grid would only leave undrawn what the rules turn
correctly. The solver measures all four numbers, which are read with `@first`
because the transformation changes them, and the rules give the same states in
every order.

`dataset.8d5021e8.json`, of the same day, selects its one kind with the same
statement, word for word. Its outputs mirror the input grid over its left, top,
and bottom edge, and that needs no more either: an object that ends on its
canvas lies on one side of each of the three edges, so its copies share no cell.

`dataset.62c24649.json`, of the same day, selects its one kind with that
statement as well, but reads `x` and `y` live, because its rules change neither.
Its outputs mirror the input grid over its right and its bottom edge, and an
object that ends on its canvas lies on one side of both.

`dataset.7fe24cdd.json`, of the same day, selects its one kind with the
statement of `dataset.46442a0e.json`, word for word, because its outputs turn
the input grid around the same corner.

`dataset.d13f3404.json`, of the same day, selects its one kind by volume, with
`$Object.kind is l7544 if $Object.volume@first is 1 else unknown`. `l7544` is a
single point, as in `dataset.3618c87e.json`, and every colored cell of an input
is one. A larger object, such as the whole picture, stays `unknown`.

`dataset.bdad9b1f.json`, of the same day, selects two kinds by the box:

```nuc
$Object.kind is l3058 if $Object.height@first is 1 and $Object.width@first > 1 else l8001 if $Object.width@first is 1 and $Object.height@first > 1 else unknown
```

`l3058` is a horizontal line, as in `dataset.e9afcf9a.json`, and `l8001` a
vertical one, as in `dataset.1b2d62fb.json`. The box decides because the solver
measures it, but not the orientation of a line that grows. A single cell and the
whole picture stay `unknown`.

`dataset.1e0a9b12.json`, of the same day, selects its one kind by the width,
with `$Object.kind is l9622 if $Object.width is 1 else unknown`. `l9622` is a
column, all colored cells of one column of the grid, and a kind of its own
rather than a line because these cells need not touch. The solver measures the
width. An object that reaches over two columns stays `unknown`.

`dataset.67e8384a.json`, of 28-Dec-2026, selects its one kind with the statement
of `dataset.62c24649.json`, word for word, because its outputs mirror the input
grid over the same two edges. Every training picture here also fills its grid,
but the mirror images do not need that. A rule that asked for it would leave the
solver's synthesized copies undrawn, because the solver moves each one a cell
right and down on a grid that grows with it.

`dataset.6430c8c4.json`, of the same day, selects two kinds by how much of the
grid an object accounts for. Its grids are built like those of
`dataset.1b2d62fb.json`, turned on their side: the panels lie above and below
the wall, so a panel is as wide as the canvas and the wall is a row. The
statement trades the canvas's width and height accordingly:

```nuc
$Object.kind is l9100 if $Object.volume@first + $Object.holes.length is canvas_width * (canvas_height - 1) / 2 else l3058 if $Object.height@first is 1 and $Object.volume@first is canvas_width else unknown
```

`l9100` is a figure, whose cells and `holes` fill one panel, and `l3058` is the
wall, a horizontal line as in `dataset.bdad9b1f.json`, here from the left edge
to the right edge. As in `dataset.f2829549.json`, the statement holds the number
of holes, which the solver cannot measure, against the volume, which it can.

`dataset.99b1bc43.json`, of the same day, selects two kinds by place. Its grids
are laid out like those of `dataset.6430c8c4.json`, but its objects list their
own cells instead of holes. Such a list is as long as the volume for every
object, so it tells no figure from the wall. The place does, in the statement of
`dataset.d23f8c26.json` turned on its side:

```nuc
$Object.kind is l9100 if (canvas_height - 1) / 2 not in $Object.y@first..<$Object.y@first + $Object.height@first else l3058 if $Object.height@first is 1 else unknown
```

`l9100` is a figure, which lies above or below the grid's middle row, and
`l3058` is the wall, which lies in it. An object that reaches across that row,
such as both figures described as one, is neither, so it stays `unknown`. The
place and the height are read with `@first` because the transformation rewrites
them. A grid with an even number of rows has no middle one, so every object on
it is a figure, as most of the solver's synthesized copies are.

`dataset.ce4f8723.json`, of the same day, selects its two kinds with that
statement as well, because its grids are laid out alike. It reads the height
live, because its figures slide as they are and no rule changes their height.

`dataset.93b581b8.json`, of the same day, selects its one kind by the box and
the volume:

```nuc
$Object.kind is l9100 if $Object.width@first is 2 and $Object.height@first is 2 and $Object.volume@first is 4 else unknown
```

`l9100` is a solid tile of two by two cells. The transformation gives each of
its corners the color of one cell, so it needs exactly these four, and a part of
a tile stays `unknown`. The statement of `dataset.4c4377d9.json` would take
every solid block, even a single cell or a row of the tile, and would need the
validation rule that goes with it there. The three numbers are read with
`@first` because the transformation changes them, and the two rules give the
same states in either order.

`dataset.99fa7670.json`, of the same day, selects its one kind with the
statement of `dataset.d13f3404.json`, word for word, because every colored cell
of its inputs is a single point as well.

`dataset.bd4472b8.json`, of the same day, selects its two kinds by size and
place, for a row of colors at the top of the grid and a gray line below it:

```nuc
$Object.kind is unknown if $Object.height@first is not 1 or $Object.volume@first is not canvas_width else l9100 if $Object.y is 0 else l3058
```

`l9100` is the top row, which grows into a striped figure, and `l3058` is any
other line across the grid, as in `dataset.6430c8c4.json`. The fallback comes
first, as in `dataset.67385a82.json`, so the condition for a whole row stands
only once. The height and the volume are read with `@first` because the
transformation changes them.

`dataset.f25ffba3.json`, of the same day, selects its one kind by place. Its
outputs mirror the lower half of the grid into the upper one:

```nuc
$Object.kind is l9100 if $Object.y@first >= canvas_height / 2 else unknown
```

`l9100` is an object in the lower half. Its mirror image lies above the middle
of the grid, so the two share no cell. An object that reaches across the middle
or lies above it stays `unknown`. The row is read with `@first` because the
transformation changes it.

`dataset.a3df8b1e.json`, of 29-Dec-2026, selects its one kind with the statement
of `dataset.d13f3404.json`, word for word, because the one colored cell of each
input is a single point as well.

`dataset.e179c5f4.json`, of the same day, selects its one kind with that
statement too, because its inputs are those of `dataset.a3df8b1e.json`.

`dataset.239be575.json`, of the same day, selects two kinds by how many squares
a figure holds. Each of its inputs shows two squares of color 2 among cells of
color 8, and the output says whether those cells link the two:

```nuc
$Object.kind is l7146 if $Object.square_count is 2 else l1548
```

`l7146` is a figure that holds both squares, and `l1548` any other one. The two
branches cover every object, as in `dataset.88a62173.json`, so none is
`unknown`. The solver does not measure `square_count`, but the dataset's
validation rule holds it against numbers that the solver measures.

`dataset.d406998b.json`, of the same day, selects its one kind with the
statement of `dataset.a416b8f3.json`, but reads the width without `@first`,
because no rule changes it. The columns to recolor are counted from the grid's
right edge, so a chain, or any part of one, only has to end on its canvas.

`dataset.ba26e723.json`, of the same day, selects its one kind with that
statement too, word for word. It counts the columns from the grid's left edge,
but its list covers the whole grid as well, so a figure, or any part of one,
only has to end on its canvas.

`dataset.a87f7484.json`, of the same day, tells an odd figure from the repeated
ones, as `dataset.88a62173.json` does, but by its shape:

```nuc
$Object.kind is l5747 if exactly 1 figure in Object: figure.points is $Object.points else l4098
```

`points` lists where a figure has its cells. Volume and orientation would not be
enough: three of the eight training shapes have four cells and point nowhere.

`dataset.2dee498d.json`, of the same day, compares tiles as
`dataset.7b7f7511.json` does, and also asks where they lie in their strip:

```nuc
$Object.kind is l4098 if $Object.x >= canvas_width / 3 else l9389 if any twin in Object: twin.parts is $Object.parts and twin.x >= 2 * canvas_width / 3 else unknown
```

Each strip holds three tiles. One beyond the first third is a repeated figure,
`l4098`. The one in the first third is the region that stays, `l9389`, if the
last third shows the same `parts` again, and otherwise `unknown`, which the
dataset's validation rule refuses.

`dataset.3af2c5a8.json`, of the same day, selects its one kind with the
statement of `dataset.62c24649.json`, word for word, because its outputs mirror
the input grid over the same two edges. A drawing does not have to reach them:
the empty cells beside it are mirrored with it.

`dataset.f9012d9b.json`, of the same day, selects its one kind from an object's
cells and `holes`, as `dataset.94f9d214.json` does, but they fill the object's
own box, because no wall or half of the grid bounds a pattern:

```nuc
$Object.kind is l9100 if $Object.volume@first + $Object.holes.length is $Object.width@first * $Object.height@first else unknown
```

`l9100` is a pattern that repeats, as in `dataset.017c7c7b.json`. A wrong number
of holes, width, height, or volume leaves it `unknown`, which its validation
rule refuses.

`dataset.a740d043.json`, of the same day, selects two kinds by comparing boxes.
Each of its inputs shows a picture on a ground of one color, and the output is
the picture, cut out:

```nuc
$Object.kind is l9100 if any ground in Object: ground.width * ground.height > $Object.width * $Object.height else l3652
```

`l9100` is the picture, and `l3652` the ground, as in `dataset.f76d97a5.json`:
no other object has a larger box. The statement does not ask whether the ground
fills the canvas, because in the solver's practice copies it does not. It gives
the same kinds in every order of the rules and of the objects.

`dataset.ea786f4a.json`, of 30-Dec-2026, selects its one kind from an object's
cells and `holes`, as `dataset.f9012d9b.json` does, but asks for exactly one
hole:

```nuc
$Object.kind is l9100 if $Object.holes@first.length is 1 and $Object.volume@first + 1 is $Object.width * $Object.height else unknown
```

`l9100` is a plate that is full but for this one cell. The two counts are read
with `@first`, because the transformation opens more holes.

`dataset.aabf363d.json`, of the same day, selects two kinds by volume. Each of
its inputs shows a figure of one color and a lone cell of another, and the
output is the figure in the lone cell's color:

```nuc
$Object.kind is l7544 if $Object.volume@first is 1 else l3397
```

`l7544` is a single point, as in `dataset.d13f3404.json`, and `l3397` the figure
that is repainted, as in `dataset.f76d97a5.json`. The two branches cover every
object, as in `dataset.88a62173.json`, so none is `unknown`. The volume is read
with `@first` because the transformation takes the point's cell away.

`dataset.68b16354.json`, of the same day, selects its one kind by the row in
which an object ends, as `dataset.a416b8f3.json` does by the column. Each of its
inputs is one pattern of several colors that fills its grid, and each output is
its top-bottom mirror image:

```nuc
$Object.kind is l9100 if canvas_height >= $Object.y@first + $Object.height else unknown
```

`l9100` is an object that ends on its canvas, as there. Such an object has its
mirror image on the canvas too, so the rule asks for no more. One that asked for
a filled grid, as every training pattern fills its own, would leave the solver's
practice copies undrawn. The row is read with `@first` because the
transformation changes it.

`dataset.d90796e8.json`, of the same day, selects three kinds by color and by
what a cell touches. Each of its inputs shows scattered cells, in some places a
green one, color 3, and a red one, color 2, side by side or one above the other.
In the output each such pair is one cyan cell:

```nuc
$Object.kind is l9389 if none partner in Object: [$Object.color@first, partner.color@first].sort() is [2, 3] and Math.hypot(partner.x - $Object.x, partner.y - $Object.y) is 1 else l3397 if $Object.color@first is 3 else l7196
```

`l3397`, the region that is repainted, is the green cell of a pair, `l7196`, a
new code, the red one, which leaves, and `l9389`, the region that stays, is
every cell without a partner. `none` of [NUC 189](../docs/nuc-0189.md) looks for
one: the two colors, sorted, are 2 and 3, and the cells are 1 apart, while cells
that touch only at a corner are farther apart. So the contact is stated once for
both. The colors are read with `@first`, because with live ones both cells of a
pair would count as cells that stay as soon as the green one is cyan. The three
branches cover every object, so none is `unknown`.

`dataset.67a3c6ac.json`, of the same day, selects its one kind with the
statement of `dataset.a416b8f3.json`, but reads the column with `@first` and the
width without it, because its transformation moves an object and keeps its
width. Its outputs are the left-right mirror images of its inputs, so an object
only has to end on its canvas, as in `dataset.68b16354.json`.

`dataset.b8cdaf2b.json`, of the same day, selects its one kind by depth and
volume. Each of its inputs shows a hat, a bar with a shorter bar on its middle,
and in the output the color inside the hat leaves the cap's two upper corners as
rays:

```nuc
$Object.kind is l9100 if ($Object.height@first if $Object.orientation % 180 is 0 else $Object.width@first) is 2 and $Object.volume@first % 2 is 0 and $Object.volume@first > max of [$Object.width@first, $Object.height@first] else unknown
```

`l9100` is a whole hat. Seen the way it points, it is two cells deep, it has
more cells than its bar, and their number is even, because a cap on the middle
leaves as many cells of the bar free on its left as on its right. The box and
the volume are read with `@first`, because the rays add to both.

`dataset.05269061.json`, of the same day, selects its one kind by box and
volume. Each of its inputs shows three diagonal stripes in three colors, and in
the output they return by turns until the grid is full:

```nuc
$Object.kind is l9100 if $Object.volume@first < $Object.width@first * $Object.height@first else unknown
```

`l9100` is a pattern that repeats, as in `dataset.f9012d9b.json`, here one that
is not finished, because it leaves cells of its box empty. The case ends with
the opposite, a full box. So the three numbers are read with `@first`: with live
ones the pattern would lose its kind as soon as it is full.

`dataset.ff28f65a.json`, of the same day, selects its one kind with the
statement of `dataset.93b581b8.json`, word for word, because every object of its
inputs is a solid square of two by two cells as well. It reads the three numbers
with `@first` for the same reason: the transformation changes them, here to
those of a single cell.

`dataset.496994bd.json`, of the same day, selects its one kind by place, as
`dataset.f25ffba3.json` does, but in the other half of the grid. Its outputs
mirror the upper half into the lower one:

```nuc
$Object.kind is l9100 if $Object.y + $Object.height@first <= canvas_height / 2 else unknown
```

`l9100` is an object that ends above the middle of the grid, so its mirror image
begins below the middle and the two share no cell. The height is read with
`@first` because the transformation changes it, and the row without it because
no rule does.

`dataset.bbc9ae5d.json`, of the same day, selects its one kind by its rows and
cells. Each of its inputs is a single row with a bar at its left end, and the
output repeats the bar below itself, one cell longer in each row:

```nuc
$Object.kind is l3058 if $Object.height@first is 1 and $Object.volume@first is $Object.width@first else unknown
```

`l3058` is a horizontal line, as in `dataset.bdad9b1f.json`, here also one of a
single cell: one row, with no gap in it. The three numbers are read with
`@first` because the transformation changes them.

`dataset.7447852a.json`, of the same day, selects its one kind by box and
volume. Each of its inputs shows one zigzag line that runs through the whole
grid:

```nuc
$Object.kind is l9100 if $Object.width is canvas_width and $Object.height is canvas_height and $Object.volume@first is canvas_width else unknown
```

`l9100` is a line that reaches all four edges of the grid and has as many cells
as the grid has columns, like the chain of `dataset.d406998b.json`. The volume
is read with `@first` because the transformation adds cells, and the box without
it because no rule changes it.

`dataset.760b3cac.json`, of the same day, selects its two kinds by place. Each
of its inputs shows two figures, one above the other, and the lower one says on
which side the upper one gains its mirror image:

```nuc
$Object.kind is l9100 if $Object.y < canvas_height / 2 else l9389
```

`l9100` is a figure that gains its mirror image, as in `dataset.4c4377d9.json`,
and `l9389` one that stays, as in `dataset.67385a82.json`. Of the numbers that
the solver measures, only the row tells the two apart in every training pair.

`dataset.29c11459.json`, of the same day, selects its one kind by box and
volume. Each of its inputs shows rows with a cell at either end, in two colors,
and the output joins the two to one line:

```nuc
$Object.kind is l7019 if $Object.volume@first is 2 and 1 in [$Object.width, $Object.height] and $Object.width * $Object.height % 2 is 1 else unknown
```

`l7019`, a new code, is a pair of ends: two cells in one row or column, with an
odd number of cells from the one to the other, so that one lies in the middle.
The volume is read with `@first` because the transformation adds cells.

`dataset.db3e9e38.json`, of the same day, selects its one kind by box and
volume. Each of its inputs shows one upright line, and the output sets shorter
and shorter columns on both sides of it:

```nuc
$Object.kind is l8001 if $Object.width@first is 1 and $Object.volume@first is $Object.height else unknown
```

`l8001` is a vertical line, as in `dataset.bdad9b1f.json`, here also one of a
single cell: one column, with no gap in it. The width and the volume are read
with `@first` because the transformation changes them, and the height without it
because no rule does.

`dataset.995c5fa3.json`, of the same day, selects its four kinds by two counts.
Each of its inputs shows three tiles, and the output each as a row in the color
of its form:

```nuc
$Object.kind is {16: l9100, 12: {0: l2228, 2: l4322, 4: l4196}[$Object.center_volume]}[$Object.volume@first]
```

The rule is a table, not a condition. `l9100` is a full tile, as in
`dataset.93b581b8.json`. The three new codes are tiles with a gap of four cells:
`l2228` in the middle, `l4322` at one edge, which takes two of the four middle
cells, and `l4196` at two opposite sides, which leaves the middle whole. An
object that the table does not hold has the kind `null`, which the validation
rule refuses, so none is `unknown`. The volume is read with `@first` because the
transformation changes it.

`dataset.cf98881b.json`, of the same day, selects its two kinds by place and
width. Its grids are built like those of `dataset.8e5a5113.json`, but each of
the three square panels holds a figure, which need not fill it:

```nuc
$Object.kind is l9100 if $Object.x@first % (canvas_height + 1) + $Object.width@first <= canvas_height else l8001 if $Object.width@first is 1 else unknown
```

`l9100` is a figure, which lies inside one panel, and `l8001` a wall, as in that
dataset. The remainder is the object's column in its panel, where the wall takes
the last of every `canvas_height + 1` columns. The figure comes first in the
statement, so one of a single full column is no wall. An object that reaches
across a wall stays `unknown`. The place and the width are read with `@first`
because the transformation changes them.

`dataset.3ac3eb23.json` selects its one kind with the statement of
`dataset.d13f3404.json`, word for word, because every colored cell of its inputs
is a single point as well.

`dataset.c59eb873.json` selects its one kind with the statement of
`dataset.46442a0e.json`, word for word. Its outputs enlarge the input grid from
its top-left corner, and that needs no more than an object that ends on its
canvas. As for `dataset.67e8384a.json`, a rule that asked for a picture that
fills its grid would leave the solver's synthesized copies undrawn.

`dataset.77fdfe62.json` selects its three kinds by color. Each of its inputs
shows a picture in a frame of lines, and one cell in each corner of the grid:

```nuc
$Object.kind is l3397 if $Object.color@first is 8 else l4830 if $Object.color@first is 1 else l7544
```

`l3397`, the region that is repainted, is the picture, `l4830`, a new code, the
frame, two rows and two columns that cross, and `l7544`, a single point, a
corner cell of any other color. The color is read with `@first` because the
transformation changes it.

`dataset.a5f85a15.json` selects its one kind by box and volume. Each of its
inputs shows diagonal lines of one color, and in the output every second cell of
each line has another:

```nuc
$Object.kind is l8001 if $Object.volume is $Object.width and $Object.width is $Object.height else unknown
```

`l8001` is a diagonal line, as in `dataset.9dfd6313.json`, here even one of a
single cell, which no pair shows. The two lines of a training pair, described as
one object, stay `unknown`. The three numbers are read without `@first` because
no rule changes them.

`dataset.dc1df850.json` selects its two kinds by color. Each of its inputs shows
a few single cells, and in the output each cell of color 2 has a ring of color 1
around it:

```nuc
$Object.kind is l7544 if $Object.color is 2 else l9389
```

`l7544` is a single point, as in `dataset.3618c87e.json`, and `l9389` a cell
that stays, as in `dataset.d90796e8.json`, here one of any other color. The
color is read without `@first` because no rule changes it.

`dataset.67a423a3.json` selects its one kind by box and volume, as
`dataset.a5f85a15.json` does. Each of its inputs shows a full row and a full
column that cross, and in the output the eight cells around the crossing have
color 4:

```nuc
$Object.kind is l1707 if $Object.volume@first is $Object.width + $Object.height - 1 else unknown
```

`l1707` is the orthogonal cross, as in `dataset.27a28665.json`: its row and its
column share one cell. A line or a staircase has as many cells but no `crossing`
to state, and then the validation rule refuses it. `volume` is read at `@first`
because a rule changes it.

`dataset.54d82841.json` selects its one kind by box and volume too. Its figures
are arches, each a row of three cells with one more cell below each end, and in
the output a cell of color 4 lies below the gap of each arch, in the lowest row
of the grid:

```nuc
$Object.kind is l8734 if [$Object.width, $Object.height@first].sort() is [2, 3] and $Object.volume@first is 5 else unknown
```

`l8734` is an arch: five cells that fill a box of 3 by 2 but for its gap. The
two sides are sorted because an arch on its side has the same shape. `height`
and `volume` are read at `@first` because a rule changes them. The numbers do
not tell it from an arch that is open at the top or from another figure of five
cells in such a box, but no pair shows one.

`dataset.10fcaaa3.json` selects its one kind with the statement of
`dataset.d13f3404.json`, word for word, because every colored cell of its inputs
is a single point as well.

`dataset.bda2d7a6.json` selects its one kind by holding its volume against its
list of colors:

```nuc
$Object.kind is l9100 if $Object.volume@first is (those ring in 1..=$Object.ring_colors@first.length: $Object.ring_colors@first[-ring] > 0).sum(ring => 8 * ring - 4) else unknown
```

`l9100` is a single shape, here a picture of square rings, one inside the other.
`ring_colors` names the color of each ring from the edge of the grid to its
center of 2 by 2 cells, 0 for an empty one. Counted from the center, the first
ring has 4 cells and each next one 8 more.

`dataset.cbded52d.json` selects its one kind by box, volume, and list:

```nuc
$Object.kind is l9100 if $Object.volume is $Object.width * $Object.height and all mark in $Object.marks@first: mark[0] < $Object.width and mark[1] < $Object.height else unknown
```

`l9100` is a full tile, as in `dataset.93b581b8.json`. `marks` lists its cells
in other colors as `[column, row, color]`, counted from the tile's own corner
because the rules compare the marks of different tiles. A place outside the
tile, as most are when counted from the corner of the grid, leaves it `unknown`.
`marks` is read at `@first` because a rule adds to it.

`dataset.75b8110e.json` selects its one kind by a property that another rule
takes from the color:

```nuc
$Object.layer is [4, 9, 6, 5].indexOf($Object.color)

$Object.kind is l9100 if $Object.layer >= 0 else unknown
```

`l9100` is a picture, as each figure of `dataset.cf98881b.json` is, and `layer`
its place in the stack, counted from the lowest. A picture in another color, or
in several, gets the layer -1 and stays `unknown`. The validation rule refuses
it, but asks for the layer and not for the kind: in an order that states the
layer last, every kind is `unknown` until then.

`dataset.3428a4f5.json` selects its two kinds by color. Its grids are laid out
like those of `dataset.99b1bc43.json`:

```nuc
$Object.kind is l3058 if $Object.color@first is 4 else l9100
```

`l3058` is the line and `l9100` a picture, as in that dataset. The statement
there finds the line by the middle row, in any color, and gives the same outputs
here. But the solver's synthesized copies stand the line upright on a grid
without a middle row, where it would count as a third picture and spoil the
other two. By its color it stays the line. The place, which the slide needs, is
left to the validation rule. The color is read with `@first` because the
transformation changes it.

`dataset.beb8660c.json` selects its one kind by box and volume. Its grids show
bars of different lengths, which the output piles up:

```nuc
$Object.kind is l8001 if [$Object.width, $Object.height].sort() is [1, $Object.volume] else unknown
```

`l8001` is a line in either direction, as in `dataset.line.json`, here even one
of a single cell. The two sides are sorted, as in `dataset.54d82841.json`,
because the solver's synthesized copies stand the bars upright. A bar with a
gap, two bars described as one, or a thicker bar stays `unknown`, and the
validation rule refuses it. The numbers are read without `@first` because no
rule changes them.

`dataset.d10ecb37.json` selects its one kind by box and volume too. Each of its
inputs is a mosaic that one block of two by two cells fills in all its turns,
and the output is the block in the corner:

```nuc
$Object.kind is l9100 if $Object.width@first % 2 is 0 and $Object.height@first % 2 is 0 and 4 * $Object.volume@first / ($Object.width@first * $Object.height@first) in [3, 4] else unknown
```

`l9100` is a pattern that repeats, as in `dataset.f9012d9b.json`, here one whose
blocks are turned. Both sides are even, and the cells come to three or four for
each block, as in the pairs. With one or two, empty cells could leave the box of
the mosaic or of its corner block smaller than the case says. A part of the
mosaic that breaks one of these conditions stays `unknown`, and the validation
rule refuses it. The numbers are read with `@first` because the transformation
changes them.

`dataset.a65b410d.json` selects its one kind with the statement of
`dataset.bbc9ae5d.json`, word for word. Each of its inputs shows a bar at the
left edge as well, and the output lets a staircase grow from it, up to the top
edge and down to a single cell. A bar that stands upright or is described with a
gap stays `unknown` and is not drawn. No other dataset selects its kinds by
rule.

A dataset has a validation rule only when its transformation depends on an
assumption that a correctly measured object can still break. Sixty-two of the
115 datasets have one; `dataset.a87f7484.json` alone has two. Such a rule opens
their `declarations` as a class-level `if` without a kind guard and throws when
an input object breaks the assumption; only in `dataset.746b3537.json`,
`dataset.4c4377d9.json`, `dataset.49d1d64f.json`, `dataset.88a62173.json`,
`dataset.9dfd6313.json`, `dataset.d23f8c26.json`, `dataset.f76d97a5.json`,
`dataset.3618c87e.json`, `dataset.662c240a.json`, `dataset.f2829549.json`,
`dataset.67385a82.json`, `dataset.7b7f7511.json`, `dataset.94f9d214.json`,
`dataset.8e5a5113.json`, `dataset.234bbc79.json`, `dataset.bc1d5164.json`,
`dataset.1b2d62fb.json`, `dataset.bdad9b1f.json`, `dataset.1e0a9b12.json`,
`dataset.6430c8c4.json`, `dataset.f9012d9b.json`, `dataset.ea786f4a.json`,
`dataset.aabf363d.json`, `dataset.b8cdaf2b.json`, `dataset.05269061.json`,
`dataset.ff28f65a.json`, `dataset.760b3cac.json`, `dataset.29c11459.json`,
`dataset.995c5fa3.json`, `dataset.a5f85a15.json`, `dataset.67a423a3.json`,
`dataset.54d82841.json`, `dataset.10fcaaa3.json`, `dataset.bda2d7a6.json`,
`dataset.cbded52d.json`, `dataset.db3e9e38.json`, `dataset.99b1bc43.json`,
`dataset.cf98881b.json`, `dataset.239be575.json`, `dataset.a87f7484.json`,
`dataset.a740d043.json`, `dataset.d90796e8.json`, `dataset.dc1df850.json`,
`dataset.75b8110e.json`, `dataset.a65b410d.json`, `dataset.2dee498d.json`,
`dataset.3428a4f5.json`, `dataset.beb8660c.json` and `dataset.d10ecb37.json`
does it follow the rules that settle the kind, and all of these but the first,
the fourth, the ninth and the ten before the last four test the kind as well.
For example, a block must reach the edge that its mirror image lies against:

```nuc
if $Object.x + $Object.width@first is not canvas_width:
    throw 'Object {{$Object.id}} must reach the right edge of the canvas'
```

The sixty-three rules state assumptions of three sorts. The first is a relation
between objects: `dataset.4c4377d9.json` requires a block,
`dataset.49d1d64f.json` and `dataset.bda2d7a6.json` a picture,
`dataset.f9012d9b.json` and `dataset.05269061.json` a pattern,
`dataset.d10ecb37.json` a mosaic and `dataset.a65b410d.json` a bar to be the
only object on its canvas, `dataset.a740d043.json` at most two objects, a ground
and a picture, `dataset.746b3537.json` all bands to start in one row or one
column, `dataset.88a62173.json` exactly one figure that is unlike the others,
`dataset.a87f7484.json` at most two different shapes, `dataset.662c240a.json`
exactly one tile that is not its own mirror image, `dataset.7b7f7511.json`
exactly one twin for each tile, `dataset.cbded52d.json` full tiles of one size,
`dataset.2dee498d.json` a strip that ends with the tile it begins with,
`dataset.234bbc79.json` a joint on each piece for every piece beside it,
`dataset.9565186b.json` one region per input color, `dataset.9af7a82c.json` a
volume of its own for each region, `dataset.beb8660c.json` a length of its own
for each bar, `dataset.a85d4709.json` a row of its own for each marker,
`dataset.f76d97a5.json` a single ground and `dataset.aabf363d.json` a single
point, whose color the figure takes, `dataset.3618c87e.json` a single ground,
which gives up a cell to each cap, `dataset.bdad9b1f.json` one line in each
direction, which meet in one cell, `dataset.760b3cac.json` one figure and one
pointer, which names its side, and `dataset.1e0a9b12.json` and
`dataset.db3e9e38.json` a column of its own for each object. The second is a
relation between an object and its box or the canvas that the rules' arithmetic
needs: `dataset.74dd1130.json` requires a square box for the diagonal mirror
axis, `dataset.6d0aefbc.json` and `dataset.6fa7a44f.json` a block that reaches
the edge its mirror image lies against, `dataset.794b24be.json` a volume of at
most one cell more than a full row, `dataset.9dfd6313.json` a line on the main
diagonal, over which its figures are mirrored, `dataset.d23f8c26.json` an object
that lies in the middle column of the canvas or beside it,
`dataset.67385a82.json` an object with enough cells to hold together in its box,
`dataset.239be575.json` a figure with enough cells to hold together around its
squares, `dataset.8e5a5113.json` an object that is the picture in the first
panel or a wall between two panels, `dataset.bc1d5164.json` an object that lies
in one corner of the canvas, clear of its middle row and middle column,
`dataset.dae9d2b5.json` a figure no wider than half of the canvas,
`dataset.3428a4f5.json` a picture on one side of the canvas's middle row,
`dataset.d90796e8.json` a single cell, because its rules measure the distance
between two objects from their corners, `dataset.dc1df850.json` a single cell as
well, because its rules lay a ring around its corner, `dataset.10fcaaa3.json`
one too, because its rules repeat and surround that place,
`dataset.67a423a3.json` a row and a column that share its crossing, because its
rules lay a ring around that place, `dataset.54d82841.json` one whole arch,
because its rules give each object one new cell, `dataset.ff28f65a.json` one
whole square, `dataset.995c5fa3.json` one whole tile and `dataset.beb8660c.json`
one whole bar, because their rules count the objects, `dataset.d10ecb37.json` a
whole mosaic, because its rules take the volume of one block as its share of the
mosaic's, `dataset.b8cdaf2b.json` a whole hat, because its rules take the width
of the brim from the cells that its box leaves empty, `dataset.29c11459.json`
both ends of a line and a middle cell between them, because its rules give that
cell a color of its own, `dataset.a5f85a15.json` one whole diagonal line,
because its rules count from its upper end, `dataset.05269061.json` a pattern
that leaves cells of its box empty, because a full box has nothing to finish,
and `dataset.f9012d9b.json` a gap that is one full box. The third is a
descriptive list that a rule reads: `dataset.25d8a9c8.json`,
`dataset.5582e5ca.json` and `dataset.6e02f1e3.json` require one entry of `parts`
per input cell, `dataset.0520fde7.json`, `dataset.44f52bb0.json`,
`dataset.99b1bc43.json`, `dataset.a87f7484.json`, `dataset.cf98881b.json`,
`dataset.75b8110e.json` and `dataset.3428a4f5.json` one entry of `points`, and
`dataset.f2829549.json`, `dataset.94f9d214.json`, `dataset.1b2d62fb.json` and
`dataset.6430c8c4.json` one entry of `holes` for each cell of its panel that a
figure leaves empty, `dataset.f9012d9b.json` one for each cell of its box that a
pattern leaves empty, `dataset.ea786f4a.json` a single one, for the only cell of
its box that a plate leaves empty, `dataset.bda2d7a6.json` one entry of
`ring_colors` for each ring of the grid, the colored ones with `volume` cells in
all, and `dataset.cbded52d.json` at most one entry of `marks` for each cell of a
tile. The solver measures `volume` from the object's cells but cannot measure
these lists.

The other fifty-three datasets, the four genesis datasets among them, have no
validation rule, because a check there would state no such assumption. At the
user's request, a dataset never gets a rule merely to have one. A check that
could never fail is left out: the solver measures `x`, `y`, `width`, `height`
and `volume` from each object's cells, so an object always fits on its canvas
and its volume always fits in its box. So is a check that only restates the
kind: a kind names a geometry, so a point is one cell, a line is one cell
thick and a corner has two arms, which always leave a cell of its box free
for an inside marker, and without a kind guard such a check would also throw
for an object of another kind, which otherwise keeps its input state or, as
`unknown`, is not drawn. So is a check that no rule depends on: a rule that
transforms each object on its own needs no relation between objects, and a
property that no rule reads needs no bound.

`dataset.27a28665.json`, one of these fifty-three, has a kind validation
instead, since 24-Dec-2026. It is the second step of the user's idea to
verify a description without its pixels, begun on this dataset, as the first
step was: the model says what an object has, the rules decide what it
is, and the kind they find has to fit what the solver measures. The dataset's
four kinds differ in nothing that the solver measures: every block is a 3 by
3 box of 5 cells. So the class asks three counts of a block's cells that the
solver does not measure, the rules select the kind from them, as the
paragraph on kinds above describes, and one rule validates every block whose
kind they found:

```nuc
if $Object.kind is not unknown and ($Object.width@first is not 3 or $Object.height@first is not 3 or $Object.volume@first is not 5):
    throw 'Block {{$Object.id}} of kind {{$Object.kind}} must have five cells in a 3 by 3 box'
```

The rule follows the selections in the dataset's `declarations`, and it gives
the same result before them or after the other rules. Unlike a validation
rule, it states no assumption of the transformation. It carries a kind guard
because it says what the four kinds require: a block that stays `unknown`
claims no shape and breaks nothing. It restates the kind in what the solver
measures, which the paragraph above leaves out wherever the implementation
names the kind and such a check could only repeat it. Here
the two sides have different sources: the kind follows from the counts that
the model gives, and the box and the volume are measured from the cells of
its mask. The rule therefore refuses a block whose answers describe one of
the four shapes while its cells are not five in a 3 by 3 box, without
comparing cells. The four kinds share one box and one volume, so one rule
states the check once, and its message names the kind with `{{$Object.kind}}`;
kinds of different sizes would each take a rule of their own. The rule reads
`@first` because the size rules and the volume rule rewrite all three
properties.

Until this version the dataset had four kind definitions instead, the first
step, of the same day: each implementation named its kind, and one rule for
each kind threw when the block's counts were not that kind's. The two
versions refuse different mistakes. A definition refused a named kind whose
counts contradict it, a wrong count included. With rule-selected kinds
nothing can contradict the counts: the right counts always give the right
kind, which a wrongly named kind no longer spoils, but a wrong count selects
another kind or leaves the block `unknown`, and no rule refuses it. In turn
the validation refuses what no definition did, a block with a kind's counts
and another volume or box. The dataset's paragraph below gives each kind's
counts and the measured numbers. In the runs of that day the two versions
matched equally often: in 20 of 20 runs each on `agentic`, and on `static`
in 11 of 17 scored runs with selected kinds against 9 of 14 with named ones.
On `static` the kind validation refused eight descriptions of this version,
and a wrong count passed unrefused in three runs. The
[record](docs/ARC-NUC-27a28665.md#version-8-and-its-variants) has every run,
and three variants that give the rules a second fact to hold a count
against, none of them adopted.

`dataset.746b3537.json` has a kind validation beside its validation rule, and it
also refuses an object whose kind the rules cannot find:

```nuc
if $Object.kind is not l9100:
    throw 'Object {{$Object.id}} must be one piece of one color'
if $Object.kind is l9100 and $Object.volume@first is not $Object.width@first * $Object.height@first:
    throw 'Band {{$Object.id}} must fill its box'
```

`dataset.27a28665.json` lets an `unknown` block pass because its use case shows
one. This dataset has no use case: every cell of its grids belongs to a band,
and an object that is no band would still be counted in the places of the
others. The first rule asks for `is not l9100` instead of `is unknown` because
an implementation that leaves a count out gives the kind `null`, which is
neither. The second holds a band to what the solver measures, so an object
that is said to be one piece and is not is refused as well. The dataset's
paragraph below says which mistakes the two rules find.

`dataset.b1948b0a.json`, which like `dataset.27a28665.json` has no validation
rule, has a kind validation between its selections and its transformation:

```nuc
if $Object.kind is not unknown and $Object.volume@first is canvas_width * canvas_height:
    throw 'Region {{$Object.id}} of kind {{$Object.kind}} must leave part of the canvas to the other color'
```

Both of its kinds are regions of a mosaic of two colors that fills the canvas,
so a region of either kind leaves some cells to the other. The recoloring needs
that, because it gives all of an object's cells one color. An object that
covers the whole canvas is the mosaic itself, described in the color of one of
its regions, and without the rule that description turns every cell red, or
none. The rule holds the volume against the canvas rather than against the
object's own box, because a true region may fill its box, as a single cell
does. `agentic` refuses the same object before any rule runs: it compares a
`color` given as a number with the colors of the object's cells. A region that
stays `unknown` is not validated, and it is not drawn.

`dataset.88a62173.json` has a kind validation ahead of its validation rule:

```nuc
if $Object.width > canvas_width / 2 or $Object.height > canvas_height / 2:
    throw 'Figure {{$Object.id}} must fit in a quarter of the canvas'
```

Both of its kinds are figures that lie in one quarter of the grid. An object
that joins two or more of them matches no single figure, so without the rule it
would be drawn as the odd one. The rule needs no kind guard, because every
object of this dataset is of one of the two kinds, and it reads the width and
the height live, because no rule changes them.

`dataset.3618c87e.json` has a kind validation between the rule that decides the
kind and its validation rule:

```nuc
if $Object.kind is l7544 and $Object.volume@first is not 1:
    throw 'Cap {{$Object.id}} must be a single cell'
```

As in `dataset.27a28665.json`, the two sides have different sources: the kind
follows from the color, and the volume is measured from the cells. The
transformation needs the single cell. It sets a cap's `y` to the bottom row,
which fits an object one row high, and it takes one cell from the ground for
each cap, so blue cells that are described as one object would count as one cap.
The rule carries a kind guard because the ground has more cells than one. It
reads the volume with `@first` because other rules change that property.

`dataset.a87f7484.json` has a kind validation ahead of its validation rules, for
the reason that `dataset.88a62173.json` has one:

```nuc
if max of [$Object.width, $Object.height] > min of [canvas_width, canvas_height]:
    throw 'Figure {{$Object.id}} must fit in one panel of the strip'
```

Its figures lie in a strip of square panels, and the shorter side of the canvas
is the side of one panel, whether the strip runs across or down.

`dataset.77fdfe62.json`, which has no validation rule, has the kind validation
of `dataset.3618c87e.json`, with `Corner` in place of `Cap`. Every object whose
color is neither the picture's nor the frame's counts as a corner cell. So the
check refuses an object described with several colors, and two corner cells of
one color described as one object. No other dataset has a kind validation.

A validation rule checks the input value with `@first` if a later rule changes
that property. For instance, the block's width doubles when it gains its
mirror image. A condition on the live width would reject the result.
The validation checks the declared properties, not whether they match the
individual pixels in a mask.

When a rule throws, Nucleoid rolls back the instance. The message identifies
the object with `{{$Object.id}}` ([NUC 187](../docs/nuc-0187.md)) and describes
the broken assumption without printing a grid. In the reference solver, this
fails the current training or prediction attempt. The same rules apply to
copies moved right and down and turned a quarter turn. If a copy breaks a
rule, the solver skips that synthesized pair without retrying it.

Every dataset writes its assignments with `is`, the opt-in assignment of
[NUC 93](../docs/nuc-0093.md), and its equality tests with `is` and `is not`,
the comparisons of [NUC 86](../docs/nuc-0086.md). Constructors set
`this.x is x`, class-level rules set `$Object.height is $Object.height@first * 2`,
and implementations construct
`o0c2414cf33eb is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=6)`;
each `target is value` builds exactly the syntax tree of `target = value`. When
a whole value, or the whole right operand of an `is` comparison, is one bare
word, it reads the name of that spelling if one exists and otherwise its own
text, so kinds and directions drop their quotes there, as in
`if $Object.kind is l6747:` and `$Object.extension_direction is right`, while
`this.kind is kind` reads the constructor's `kind` parameter. No dataset
program defines a name with those spellings, and the solver adds only
`canvas_width` and `canvas_height`. Inside the value of an `is` assignment,
the item words of [NUC 95](../docs/nuc-0095.md) read the same way, so every
implementation that names its kind passes it as a bare word, as in
`kind=l9100` or
`kind=unknown`, which the kind guards compare as whole right operands, as in
`if $Object.kind is l1707:`. The rules of `dataset.27a28665.json` and
`dataset.b1948b0a.json`, which select the kind, assign it as a bare word as
well, as in
`$Object.kind is l2404` and `$Object.kind is unknown`, and both branches of the
conditional value in `dataset.746b3537.json`, `dataset.4c4377d9.json`,
`dataset.49d1d64f.json`, `dataset.88a62173.json`, `dataset.a79310a0.json`,
`dataset.6f8cd79b.json`, `dataset.a416b8f3.json`, `dataset.94f9d214.json`,
`dataset.234bbc79.json`, `dataset.bc1d5164.json`, `dataset.46442a0e.json`,
`dataset.8d5021e8.json`, `dataset.62c24649.json`, `dataset.7fe24cdd.json`,
`dataset.d13f3404.json`, `dataset.1e0a9b12.json`, `dataset.67e8384a.json`,
`dataset.93b581b8.json`, `dataset.99fa7670.json`, `dataset.f25ffba3.json`,
`dataset.a3df8b1e.json`, `dataset.e179c5f4.json`, `dataset.239be575.json`,
`dataset.d406998b.json`, `dataset.ba26e723.json`, `dataset.a87f7484.json`,
`dataset.3af2c5a8.json`, `dataset.f9012d9b.json`, `dataset.a740d043.json`,
`dataset.ea786f4a.json`, `dataset.aabf363d.json`, `dataset.68b16354.json`,
`dataset.67a3c6ac.json`, `dataset.b8cdaf2b.json`, `dataset.05269061.json`,
`dataset.ff28f65a.json`, `dataset.496994bd.json`, `dataset.bbc9ae5d.json`,
`dataset.7447852a.json`, `dataset.760b3cac.json`, `dataset.29c11459.json`,
`dataset.db3e9e38.json`, `dataset.3ac3eb23.json`, `dataset.c59eb873.json`,
`dataset.a5f85a15.json`, `dataset.dc1df850.json`, `dataset.67a423a3.json`,
`dataset.54d82841.json`, `dataset.10fcaaa3.json`, `dataset.bda2d7a6.json`,
`dataset.cbded52d.json`, `dataset.75b8110e.json`, `dataset.3428a4f5.json`,
`dataset.beb8660c.json`, `dataset.d10ecb37.json` and `dataset.a65b410d.json`,
all three in `dataset.d511f180.json`, `dataset.9dfd6313.json`,
`dataset.d23f8c26.json`, `dataset.f76d97a5.json`, `dataset.3618c87e.json`,
`dataset.662c240a.json`, `dataset.f2829549.json`, `dataset.67385a82.json`,
`dataset.7b7f7511.json`, `dataset.8e5a5113.json`, `dataset.1b2d62fb.json`,
`dataset.bdad9b1f.json`, `dataset.6430c8c4.json`, `dataset.99b1bc43.json`,
`dataset.ce4f8723.json`, `dataset.bd4472b8.json`, `dataset.2dee498d.json`,
`dataset.d90796e8.json`, `dataset.cf98881b.json` and `dataset.77fdfe62.json` and
all four in `dataset.d4469b4b.json` are bare words, which
[NUC 94](../docs/nuc-0094.md) reads. `dataset.995c5fa3.json` takes its kinds
from a table instead, whose values are item words and whose keys need no quotes
either.
Only the default of the `kind` parameter keeps its
quotes, `kind: str = 'default'`: accepted Nucleoid takes only a literal as a
parameter default and rejects the bare `kind: str = default` with
`SyntaxError: Expected a scalar literal parameter default`. The other
exception is the error message that a validation rule or a kind validation
throws, whose text holds spaces and double braces that no bare word can
spell. `dataset.d511f180.json`, `dataset.a79310a0.json`,
`dataset.d4469b4b.json`, `dataset.6f8cd79b.json`, `dataset.a416b8f3.json`,
`dataset.46442a0e.json`, `dataset.8d5021e8.json`, `dataset.62c24649.json`,
`dataset.7fe24cdd.json`, `dataset.d13f3404.json`, `dataset.67e8384a.json`,
`dataset.ce4f8723.json`, `dataset.93b581b8.json`, `dataset.99fa7670.json`,
`dataset.bd4472b8.json`, `dataset.f25ffba3.json`, `dataset.a3df8b1e.json`,
`dataset.e179c5f4.json`, `dataset.d406998b.json`, `dataset.ba26e723.json`,
`dataset.3af2c5a8.json`, `dataset.68b16354.json`, `dataset.67a3c6ac.json`,
`dataset.496994bd.json`, `dataset.bbc9ae5d.json`, `dataset.7447852a.json`,
`dataset.3ac3eb23.json` and `dataset.c59eb873.json` have neither, so their code
holds no quote.
`static\src\lib\nucleoid.ts` passes no syntax flag: the runtime reads `is`
assignments without one since `d945213`, which removed the opt-in syntax
options, so the solver needs that runtime or later. An older runtime reads
`o0c2414cf33eb is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=6)` as
three juxtaposed statements and raises `ReferenceError`. The solver's own
`canvas_width = 3` and `canvas_height = 3` lines keep `=`, which reads the
same. Every snapshot is the state that the same rules give when spelled with
`=`.

The code fields contain no comments. Here are the class, declarations and
first implementation from `dataset.9565186b.json`. An object groups all
cells of one color. The validation rule checks that no other object has
that input color. The transformation compares volumes, not pixels:

```nuc
class Object(kind: str = 'default', x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):
    this.kind is kind
    this.x is x
    this.y is y
    this.width is width
    this.height is height
    this.orientation is orientation
    this.volume is volume
    this.color is color

if not exactly 1 region in Object: region.color@first is $Object.color@first:
    throw 'Region {{$Object.id}} shares its input color with another region'

if $Object.kind is l9100 and any other in Object: other.volume > $Object.volume:
    $Object.color is 5

ofd8da1fb82d2 is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=315, volume=5, color=2)
```

Every `input_instance_matrix` has exactly its pair's `input_matrix` row and
column counts, and every `output_instance_matrix` has exactly its pair's
`output_matrix` row and column counts, even when the two canvases differ.
Both masks are rectangular, with the object's cells at their canvas coordinates
and every other cell padded with `0`. For a nonempty mask, the state's `x`
and `y` record its nonzero bounding-box origin, not an offset to apply again.
This framing is separate from `output_canvas`'s final composition mode.

Each dataset also sets `output_canvas`, how its output matrices are framed.
`EXACT` outputs keep the input matrix's dimensions, while `FIT` outputs are
cropped to the nonzero bounding box of their content. `dataset.0520fde7.json`,
`dataset.1b2d62fb.json`, `dataset.234bbc79.json`, `dataset.239be575.json`,
`dataset.27a28665.json`, `dataset.28bf18c6.json`, `dataset.2dee498d.json`,
`dataset.3428a4f5.json`, `dataset.44f52bb0.json`, `dataset.6430c8c4.json`,
`dataset.662c240a.json`, `dataset.746b3537.json`, `dataset.75b8110e.json`,
`dataset.77fdfe62.json`, `dataset.7b7f7511.json`, `dataset.88a62173.json`,
`dataset.94f9d214.json`, `dataset.995c5fa3.json`, `dataset.99b1bc43.json`,
`dataset.9af7a82c.json`, `dataset.a740d043.json`, `dataset.a87f7484.json`,
`dataset.bc1d5164.json`, `dataset.ce4f8723.json`, `dataset.cf98881b.json`,
`dataset.d10ecb37.json`, `dataset.d4469b4b.json`, `dataset.d631b094.json`,
`dataset.dae9d2b5.json`, `dataset.f2829549.json`, `dataset.f9012d9b.json`,
`dataset.fafffa47.json`, and `dataset.ff28f65a.json` are `FIT`; the other
datasets are `EXACT`. Each output of `dataset.0520fde7.json`,
`dataset.1b2d62fb.json`, `dataset.2dee498d.json`, `dataset.3428a4f5.json`,
`dataset.6430c8c4.json`, `dataset.94f9d214.json`, `dataset.99b1bc43.json`,
`dataset.a87f7484.json`, `dataset.ce4f8723.json`, `dataset.cf98881b.json`,
`dataset.f2829549.json` and `dataset.fafffa47.json` is one panel of its input,
and each output of `dataset.75b8110e.json` and `dataset.88a62173.json` one
quarter. `FIT` frames these only when the drawn cells reach all four edges of
the panel or the quarter, as their paragraphs describe. Each output of
`dataset.234bbc79.json` keeps the rows of its input, so `FIT` frames it only
when the closed chain reaches both the top row and the bottom row. Each output
of `dataset.bc1d5164.json` is 3 by 3, so `FIT` frames it only when the closed
figures reach all four of its edges. The outputs of `dataset.ff28f65a.json` are
3 by 3 as well, and only four or five cells reach all four edges. Those of
`dataset.d10ecb37.json` are 2 by 2, and their three or four cells always reach
all four edges. Each output of `dataset.77fdfe62.json` is the field inside a
frame of lines, so `FIT` frames it only when the picture reaches all four edges
of the field.

[`dataset.pdf`](dataset.pdf) shows every instruction dataset for reading.
Its contents pages list each dataset's `output_canvas`, pair and instance
counts, and page, with links and bookmarks. Each dataset follows in filename
order, on its own pages, with its `class_declaration`, `declarations`, and
`output_canvas`, then one box per pair: its `input_matrix` and
`output_matrix` drawn as grids in the terminal's colors, and one row per
instance with its `input_instance_matrix` and `output_instance_matrix` and its
`implementation`. Small grids put the instance rows beside the pair's grids;
larger ones stack them below. `bun run dataset:pdf` regenerates it from the
dataset files alone, through `dataset\catalog.ts` and the dependency-free
writer `static\src\lib\pdf.ts`, without model calls. It stops with an error on a
dataset that is not valid JSON, or when the dataset files differ from what
`document()` reads. Equal datasets give equal bytes, so an unchanged PDF
shows no diff. `/arc-dataset` regenerates it whenever it writes or changes a
dataset; never edit it by hand.

`dataset.017c7c7b.json` annotates the three original training pairs from
`data\training\017c7c7b.json`, in order, followed by its test pair, four
pattern instances in total, one per pair. Every input retains its original
6 by 3 canvas, colors, positions, and zero cells, and every output its
original 9 by 3 canvas. Each input holds one color-1 pattern whose cells touch
through edges or corners, only through corners in the second training pair;
each object is that whole pattern, 9, 9, 8, and 10 cells, and zero cells are
background. Each pattern's box starts at the canvas's top-left corner and is
6 rows tall, as tall as its canvas, and 3, 3, 2, and 3 columns wide. Its rows
repeat down the box every 4, 2, and 3 rows in the training pairs and every 3
rows in the test pair. Each output grows the pattern down to 9 rows, one and a
half times its height, continuing it in color 2 while its top row stays in
place. Appending the pattern's first half, its top three rows, would
reproduce the second and third training outputs and the test output, whose
periods divide the height, but not the first training output: its pattern
repeats every four rows, so the rows added below repeat its rows 2 to 4, and
its row 7 is 0, 2, 2 rather than 2, 2, 0. The class takes the optional `kind`
first, then `x`, `y`, `width`, `height`, `orientation`, `volume`, `color`
and `period`, with no parts list or canvas size. `width` and `height` are
the column and row counts of the input mask's nonzero bounding box, `volume`
counts its nonzero cells, and `period` is the number of rows after which the
pattern starts over. Each implementation passes `width` and
`height` right after `y`, such as `width=3, height=6` for the first training
input.
`period` is the smallest number of rows such that every row of the box equals
the row that many rows below it, wherever that row is still inside the box;
like `height`, it is measured on the pattern's own box rather than the canvas.
Every implementation passes `kind=l9100` first for its pattern, as in
`kind=l9100, x=0, y=0, width=3, height=6, orientation=0, volume=9, color=1, period=4`
for the first training input, so no instance takes the default.
One class-level `if` block holds every rule and selects the patterns by their
kind, `if $Object.kind is l9100:`, with the comparison `is` of
[NUC 86](../docs/nuc-0086.md); the condition reads the live kind, which never
changes, because no rule assigns `kind`, so each pattern keeps its input kind
in its output. The block introduces one
property, `extension_direction`, which is absent before the rules run and is
`down`, as in `dataset.line.json`.
The rules also rewrite `height` to `$Object.height@first * 3 / 2`, 9 rows, the
pattern's one change in size, and `color` to 2. They leave `width` unchanged,
because the pattern grows down only and each output's box is as wide as its
input's, 3, 3, 2, and 3 columns, and they leave `x` and `y` unchanged because
the pattern keeps its top-left origin. The training pairs alone also fit a
fixed 9-row output; the rules scale the pattern's height instead. The three
rules share one block because separate `if` rules with the same condition
text replace each other, so three blocks headed `if $Object.kind is l9100:`
would keep only the last rule. An object of any other kind, such as the
default `default` or an invented kind such as `l5555`, matches no guard, so no
rule changes it, and its output state equals its input state. Native
output snapshots are captured with the pair's implementation followed by
`Object[:]`. Kinds identify the geometry: `l9100` is a single shape, as in
`dataset.28bf18c6.json` and `dataset.6150a2bd.json`, here a pattern whose rows
repeat every `period` rows, in its input and in its output. Input masks retain
each pair's full-size 6 by 3 input canvas, with zero cells padded `0`, and
output masks the complete 9 by 3 output; merging them reproduces each pair's
input and output. `output_value.x` and `output_value.y` record the grown
pattern's nonzero bounding-box origin, and `width` and `height` give its size.
The rules leave `volume` at its input value, so in all four pairs the native
output state counts fewer cells than the output mask contains.
`output_canvas` is `EXACT`: the composed canvas starts at the input's 6 by 3
dimensions and grows only to retain the pattern placed down to row 8, giving
the 9 by 3 outputs, while `FIT` would crop the empty right column of the third
training output. Orientation is 0 in both states because the pattern is not
turned. The test pair follows the training pairs at the same level and is
annotated by the same rules. The guard's kind and the implementations' kinds
are bare words, so the class default `'default'` is the dataset's only quote.

`dataset.0520fde7.json` annotates the three exact original training pairs from
`data\training\0520fde7.json`, in order, followed by its test pair at the same
level, in the single canonical `dataset\dataset.0520fde7.json`, twelve figure
instances in total, three per pair. Every input retains its original 3 by 7
canvas, 3 rows of 7 columns, and every output its original 3 by 3 canvas, with
their colors, positions, and zero cells. Each input shows two 3 by 3 panels on
either side of a color-5 wall, the canvas's middle column, with one color-1
figure in each panel. Each output is one panel: it lays the right panel over
the left one and paints color 2 every cell that both figures cover, while every
other cell is 0. Each object is a whole figure, the unit seen first, listed
from left to right: the left figure, the wall, and the right figure, including
disconnected pieces, as in the right figure of the third training pair. The
big-picture formulation of `dataset.dae9d2b5.json`, which slides the right
figure onto the left panel and lets the solver merge the figures' masks, falls
short here: merging masks only adds cells, so it gives the union of the two
figures, never their overlap. Each object therefore also lists its own cells,
while it stays a whole figure. The pairs do not settle how the panels
correspond. The third training pair rules out a top-bottom mirror and a half
turn, but the right figure of every pair is its own left-right mirror image, so
folding the right panel over the wall gives the same outputs as sliding it. The
rules slide it, because every cell then moves the same way and neither panel is
turned, as in `dataset.dae9d2b5.json` and `dataset.fafffa47.json`, a choice
fixed from the training pairs before the test pair was read. The class takes
the optional `kind` first, then the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, then `points` as its only descriptive
property, as in `dataset.44f52bb0.json`: the `[column, row]` canvas position of
each of the object's cells in reading order, such as `[[0, 0], [1, 1], [0, 2]]`
for the left figure of the first training input. Every value can be read from
the object's own mask: the class takes no color, panel, role, or canvas size,
and no implementation says which cells of the two panels correspond. Every
implementation passes `kind=l9100`, a single shape, for the figures and the
wall alike, so no label sets apart the object that is drawn, and no instance
takes the default. Two class-level rules state the transformation. The first,
`if $Object.kind is l9100:`, introduces `overlap`, absent before the rules run,
as
`$Object.points.map(point => [point[0] - (canvas_width + 1) / 2, point[1]]).filter(point => any other in Object: other.points.includes(point))`:
the object's points, slid one panel to the left, that are points of another
object too. The slide is as wide as a panel and the wall together,
`(canvas_width + 1) / 2`, 4 of the 7 columns. The quantifier `any` of
[NUC 62](../docs/nuc-0062.md) reads the class's whole population, and `includes`
matches the `[column, row]` lists with the deep equality of
[NUC 61](../docs/nuc-0061.md). The rule's second statement,
`$Object.volume is $Object.overlap.length`, counts the cells that are left. Both
statements hold for every object, and they alone decide which one is drawn: the
right figure lands on the left one and keeps the cells that both cover, while
the left figure and the wall slide off the canvas, where no object has a point,
so their `overlap` is empty and their `volume` is 0. Those two keep their
position, box, and orientation, as a cleared row does in
`dataset.25d8a9c8.json`, and their output masks are empty. The second rule,
`if $Object.kind is l9100 and $Object.overlap.length > 0:`, describes the object
that is drawn: it introduces `fill_color` as 2 and sets `x`, `y`, `width`, and
`height` to the bounding box of `overlap` with the list extremes of
[NUC 69](../docs/nuc-0069.md), as `dataset.fafffa47.json` does for its shared
empty cells. Its condition spares the objects without an overlap, whose box
those extremes would leave `null`. It tests `overlap` rather than `volume`,
which is above 0 before the first rule runs, because a class-level `if` keeps
its effect when its condition later turns false. No rule names the wall or
compares a color. Taking the slide's width from the wall, found by its color or
by its one-column box, reproduces the training pairs as well, but only while
the wall is an object of its own; the canvas gives the same width, and the rules
the same output, when a figure arrives in pieces or joined to the wall. The
rules give the same states in every creation order, in every order of the rules,
and before or after the objects. The declarations open with the validation rule
`if $Object.points.length is not $Object.volume@first:` of
`dataset.44f52bb0.json`, which requires one point per input cell: the solver
measures `volume` but not `points`, and a missing point would silently drop a
cell from the overlap. It reads the input volume with `@first`, because the
`overlap` rule changes `volume`. An object of any other kind, such as the
default `default` or an invented kind such as `l5555`, matches neither
transformation rule and keeps its input state, although another object can still
land on its points. Native snapshots start with the pair's `canvas_width` and
`canvas_height`, and output snapshots are captured with all of the same pair's
implementations together, followed by `Object[:]`. Input masks retain each
pair's full-size 3 by 7 input canvas and output masks the complete 3 by 3
output, each padded with `0` outside the object; merging them reproduces each
pair's input and output. The wall's box is 3 by 1, rows by columns, at `x` 3 in
every pair. The left figures' boxes are 3 by 2 in the first training pair and 3
by 3 in the others, and the right figures' 2 by 3, 3 by 3, 2 by 3 at `y` 1, and
3 by 3. The overlaps hold 1, 3, 2, and 2 cells in boxes of 1 by 1, 3 by 2, 2 by
3, and 1 by 3, whose nonzero bounding-box origins `output_value.x` and
`output_value.y` record: 1 and 1, 1 and 0, 0 and 1, and 0 and 0. `output_canvas`
is `FIT`, because each output is one panel, smaller than the input canvas that
`EXACT` keeps, as in `dataset.fafffa47.json`. `FIT` crops the composed canvas to
the overlap, though, which reaches all four edges of the panel in no pair, so
neither mode frames these outputs. The solver places every output crop at its
output position, so the left three columns of its composed canvas equal every
output, but no current mode frames the canvas to one panel. Orientation is the
direction each object points: 90 for the left figure of the first training pair,
a chevron that points right, and 0 for every other object, since the wall is a
vertical line without a head and the other figures are neither lines, corners,
nor chevrons. No rule sets `orientation`, because no figure turns. The right
figures' 0 also fits the single cell and the scattered cells that they become,
except in the second training pair, whose three shared cells form a chevron that
points right, 90 by the shape convention: the rules derive no direction for an
overlap, so its output state keeps 0. The guards' and the implementations' kinds
are bare words, so the dataset's only quotes are the class default `'default'`
and the validation message. The test pair is annotated by the same rules.

`dataset.05269061.json` annotates the three original training pairs from
`data\training\05269061.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.05269061.json`, four pattern instances in
total, one per pair. Every input and output retains its original 7 by 7 canvas,
its colors, positions, and zero cells. Each input shows three diagonal stripes
in three colors, which rise to the right from edge to edge: side by side in the
first two training pairs, with one gap between them in the third and with two in
the test pair. In the output each stripe returns every three diagonals, and
together they fill the grid.

So a cell's color depends only on its diagonal, that is, on its column plus its
row, modulo 3. Of 163 ways to divide the grid by a number of its cells, such as
the column, the row, or a remainder of either, this is the only one that gives
each part one color in every output and shows a cell of each part in every
input. The pairs leave open whether the step is three or the number of stripes,
and whether the gaps count. By the order of the stripes alone, 30 of the 80
arrangements that fill the grid would recolor a stripe, while every cell of the
training inputs keeps its color. So the rules leave each stripe in its place.

Each object is the whole pattern, the figure seen first, with 6, 12, 15, and 11
cells in boxes of 3 by 3, 5 by 5, and twice 7 by 7. The stripes fill the grid
only together, and one of a single cell, as in the first training pair, shows no
direction. One object for each stripe gives the same outputs, but in the
solver's practice copies each would turn about its own box, and all three would
land on one diagonal. The class takes the six standard properties. The input
shows the color, the place, and the direction of every stripe, so the one case
adds only their step, `$Object.stripe_period is 3`, and lets the box fill the
grid, as in `dataset.e179c5f4.json`. The step counts diagonals, while the
`period` of `dataset.f9012d9b.json` counts columns and rows: steps of three
columns and three rows alone leave 12 cells of the first output open. The rules
create `kind` and `stripe_period`. Masks and native snapshots are made as in
`dataset.62c24649.json`, `output_canvas` is `EXACT`, and `orientation` is 0 in
both states, because three stripes together are no line.

The validation rule, `if $Object.kind is not l9100 or Object.length > 1:`, asks
for an unfinished pattern that is alone on its canvas, because the case gives
every object the whole grid. Its message is the dataset's only quote. The rules
give the same states in any order. They were fixed from the training pairs
before the test pair was read, and they annotate it unchanged. Offline, they
refused all 537 divisions into two or more objects that were tried and 127 of
416 wrong descriptions. Of the others, 269 still give the right output. The last
20 leave out stripes and draw nothing or not every cell, which `agentic` notices
by measuring.

`dataset.0ca9ddb6.json` annotates the three training pairs from
`data\training\0ca9ddb6.json`, followed by its test pair and, at the user's
request, one synthesized use case, with sixteen point instances in total (2,
5, 3, 5, and 1 per pair).
Color-1 points gain color-7 orthogonal neighbors; color-2 points gain color-4
diagonal neighbors. Color-6 and color-8 points remain unchanged.
The class takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, `volume`, and `vertex_color`. Every point is 1 by 1, so
each implementation passes `width=1, height=1` and `volume=1`.
Each point of a known color takes `kind=l7544`, as in
`kind=l7544, x=2, y=3, width=1, height=1, orientation=0, volume=1, vertex_color=2`,
so no instance takes the default.
The declarative rules introduce `marker_color`, which is absent before the
rules run, and, in the same branches that shift the origin, grow each cross
to 3 by 3 with `$Object.width is $Object.width@first + 2` and
`$Object.height is $Object.height@first + 2`, and count its point and four markers
with `$Object.volume is $Object.volume@first + 4`; color-6 and color-8 points keep
their 1 by 1 size and volume 1. The two branches are guarded by
`if $Object.kind is l7544 and $Object.vertex_color is 1:` and
`if $Object.kind is l7544 and $Object.vertex_color is 2:`, with `is`, the
spelling of `==` that [NUC 86](../docs/nuc-0086.md) adds: each selects the
points of one color, and its kind test reads the live kind, which never
changes, because no rule assigns `kind`. Their conditions differ in the
color, so both branches stand, while separate `if` rules with the same
condition text would replace each other. An object of any other kind, such
as the default `default` or an invented kind, matches neither branch,
whatever its color, so no rule changes it, and its output state equals its
input state. The branches read colors 1 and 2, and the training pairs show
colors 1, 2, 6, and 8, so a point of any other color is unknown: the use
case, the dataset's last pair, holds one point of color 3, which none of the
pairs shows, at the center of an otherwise zero 9 by 9 canvas, with
`kind=unknown, x=4, y=4, width=1, height=1, orientation=0, volume=1, vertex_color=3`.
It matches neither branch. An unknown object is not drawn, so a third block,
`if $Object.kind is unknown:` with the body `$Object.volume is 0`, leaves it no
cell: its output state keeps its position, its 1 by 1 box, and its color with
`volume` 0, and its output mask and the pair's output are empty.
Kinds identify the geometry: `l7544` is a single point of a training color,
and every point keeps that kind in its output, its cross included.
Every instance mask retains the complete 9 by 9 canvas. Each state's `x`
and `y` locate the object on that canvas. For a cross, the output state gives
the shifted pattern origin, derived from the original point coordinates with
`@first` anchors, the pattern's size, equal to its output mask's bounding
box, and its volume, the output mask's number of nonzero cells. Orientation
is 0 in both states because the patterns are symmetric.
The test pair follows the training pairs at the same level, and the use case
follows the test pair, all annotated by the same rules. The guards' kind and
the implementations' kinds are bare words, so the class default `'default'` is
the dataset's only quote.
`document()` includes it in the shared few-shot context for every run by
default.

`dataset.0d3d703e.json` annotates the four original training pairs from
`data\training\0d3d703e.json`, in order, followed by its test pair and, at the
user's request, one synthesized use case, sixteen stripe instances in total,
three per original pair and one in the use case. Every original input and
output retains its 3 by 3 canvas, colors, and positions. Each original input
is three vertical stripes side by side, each one column wide and three rows
tall and each of its own color, so no cell is zero; each object is one
stripe, 3 cells of one color, listed from left to right. Each output keeps
every stripe in place and
swaps its color for its partner: the colors form four pairs, 1 and 5, 2 and 6,
3 and 4, and 8 and 9, whose two colors trade places. The training pairs show
every pair in both directions: 1 turns 5 in the first and 5 turns 1 in the
third, 2 turns 6 in the first, second, and fourth and 6 turns 2 in the third,
3 turns 4 in the first and second and 4 turns 3 in the fourth, and 8 turns 9
in the second and third and 9 turns 8 in the fourth; colors 0 and 7 do not
appear. Colors are categorical, and no arithmetic relates the partners, whose
differences are 4, 4, 1, and 1, so the rule consults the pairs as data.
The class takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, and `volume`, then `color` as its only descriptive scalar,
with no partner color or canvas size. `width` and
`height`, the column and row counts of the stripe's bounding box, and `volume`,
the number of its nonzero cells, are 1, 3, and 3 for every stripe.
Each stripe of a known color takes `kind=l6953`, as in
`kind=l6953, x=0, y=0, width=1, height=3, orientation=0, volume=3, color=3`,
so no instance takes the default. One class-level `if` block,
`if $Object.kind is l6953:`, selects the stripes with the comparison `is` and
holds the one rule, which rewrites `color` as
`[[1, 5], [2, 6], [3, 4], [8, 9]].find(pair => pair.includes($Object.color@first)).find(partner => partner is not $Object.color@first)`:
the list states each pair once, the first `find` selects the pair that
includes the stripe's input color, and the second `find` takes the other color
of that pair: the comparison `is not` of [NUC 86](../docs/nuc-0086.md), the
spelling of `!=`, holds only for the color that differs from the input color.
The `@first` anchors read the input color because the rule
rewrites `color` itself; a dictionary from every color to its partner would
state each pair twice. The two callbacks are chained rather than nested, so
each reads only its own parameter and the stripe. The guard reads the kind
without an `@first` anchor because no rule rewrites it. An object of any
other kind, such as the default `default` or an invented kind, matches no
guard, so it keeps its color, even one that a pair swaps, and its output
state equals its input state. A color-7 stripe of kind `l6953` would find no
pair and get the color null, so a stripe whose color is not one of the
training colors is unknown: the use case, the dataset's last pair, holds one
color-7 stripe in the middle column of an otherwise zero 3 by 3 canvas, with
`kind=unknown, x=1, y=0, width=1, height=3, orientation=0, volume=3, color=7`.
It does not match the stripes' guard. An unknown object is not drawn, so a
second block, `if $Object.kind is unknown:` with the body
`$Object.volume is 0`, leaves it no cell: its output state keeps color 7, its
position, and its 1 by 3 box with `volume` 0, and its output mask and the
pair's output are empty.
The rules create no
property and leave `x`, `y`, `width`, `height`, `orientation`, and the kind
unchanged, since a stripe keeps its size when it changes color, so input
and output states share the same keys. Native output snapshots are captured
with all of the same pair's implementations together, followed by `Object[:]`.
The kind `l6953` is a vertical bar of a training color, in both states.
Input masks retain each pair's
full-size 3 by 3 input canvas and output masks the complete 3 by 3 output,
each padded with `0` outside its object; merging them reproduces each pair's
input and output. `output_value.x` and `output_value.y` record the stripe's
nonzero bounding-box origin.
`output_canvas` is `EXACT` because each output keeps its input's canvas.
Orientation is 0 in both states because the stripes are vertical and not
turned. The test pair follows the training pairs at the same level, and the
use case follows the test pair, all annotated by the same rules. The guard's
kind and the implementations' kinds are bare words, so the class default
`'default'` is the dataset's only quote.

`dataset.10fcaaa3.json` annotates the four original training pairs from
`data\training\10fcaaa3.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.10fcaaa3.json`, nine cell instances in total,
1, 2, 2, and 1 in the training pairs and 3 in the test pair. Every input retains
its original canvas, 2 by 4, 3 by 4, 5 by 3, 4 by 4, and 6 by 5, rows by
columns, and every output its own, with twice as many of both, cell for cell.
Each input shows one to three single cells of one color. The output shows this
grid four times, two across and two down, and every empty cell that touches a
colored one at a corner has color 8.

The training pairs settle this. Of 4,096 ways to fill the four quarters with the
grid or a turn or mirror image of it, only four plain copies give the colored
cells of all outputs. Of 90,112 ways to surround those, one gives the rest: the
four corner places, except where a colored cell lies, found after the grid is
repeated, so that they reach across the seams but not around the outer edges.

The figures seen first are the colored cells, and the output repeats and
surrounds each of them, so each object is one cell. The whole grid falls short
as an object, because its box and volume do not say where its cells lie. The
class has no property beyond the standard ones, the masks and snapshots are as
in `dataset.46442a0e.json`, and `output_canvas` is `EXACT`. The first object is
`ofdbe861ca493 is Object(x=1, y=1, width=1, height=1, orientation=0, volume=1)`.
One `if $Object.kind is l7544:` draws a cell's copies and their corners:

```nuc
$Object.centers is (those row in 0..<2 * canvas_height, column in 0..<2 * canvas_width: column % canvas_width is $Object.x@first and row % canvas_height is $Object.y@first).map(cell => [cell.column, cell.row])
$Object.corners is (those row in 0..<2 * canvas_height, column in 0..<2 * canvas_width: (any center in $Object.centers: Math.abs(column - center[0]) is 1 and Math.abs(row - center[1]) is 1) and none point in Object: [column, row] in point.centers).map(cell => [cell.column, cell.row])
$Object.corner_color is 8
$Object.x is min of $Object.centers.concat($Object.corners)[:, 0]
$Object.y is min of $Object.centers.concat($Object.corners)[:, 1]
$Object.width is max of $Object.centers.concat($Object.corners)[:, 0] - $Object.x + 1
$Object.height is max of $Object.centers.concat($Object.corners)[:, 1] - $Object.y + 1
$Object.volume is $Object.centers.length + $Object.corners.length
```

`centers` holds the four places of the cell, the width and the height of the
grid apart, and `corners` every empty place that touches one of them at a
corner, both counted from the corner of the larger grid. `corner_color` is the
corners' color; the centers keep the cell's own. A place is empty when it is a
center of no object: in the second pair, a copy of one cell lies at a corner of
the other, across the seam. The box and `volume` measure both lists, because a
corner can fall outside the grid or on another cell. An empty place at the
corners of two cells is in the lists of both, as in the third and the test pair.

The rules create `kind`, `centers`, `corners`, and `corner_color`, and give the
same states in every order. They were fixed from the training pairs before the
test pair was read, and they annotate it unchanged. The composed canvas lacks
the blank last column of two outputs and the blank last row of one of them,
which the score crops too. No pair shows cells that touch within one grid or
differ in color; the rules keep them all and surround each where there is room.

The validation rule refuses an object that is not a single cell, because the
rules repeat and surround only the place that `x` and `y` name. Its message is
the dataset's only quote. Offline, it refused both divisions of a training grid
that join two cells, and one object for each cell gave the right output. Of 500
descriptions with one thing wrong the rules refused 99, 226 still gave the right
output, and `agentic` notices the other 175 on any input. The solver's
synthesized copies of all four training pairs validate.

`dataset.1b2d62fb.json` annotates the five original training pairs from
`data\training\1b2d62fb.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.1b2d62fb.json`, eighteen instances in total,
three per pair. Every input retains its original 5 by 7 canvas, 5 rows of 7
columns, and every output its original 5 by 3 canvas, with their colors,
positions, and zero cells. Each input shows two 5 by 3 panels on either side of
a color-1 wall, the canvas's middle column, with a color-9 figure in each panel.
Each output is one panel: it lays the right panel over the left one and paints
color 8 every cell that both figures leave empty, while every other cell is 0.
The training pairs settle this. Of 256 explanations, each panel as it lies,
mirrored left to right or top to bottom, or turned by a half, combined with each
of the 16 ways to paint a cell by which of the two figures cover it, only this
one gives all five outputs, and no other gives more than one. That is how the
grid reads as a whole, and the rules say just that. Two simpler forms of it fall
short, as they do in `dataset.f2829549.json`. Sliding one figure onto the other
and letting the solver merge their masks, as `dataset.dae9d2b5.json` does, gives
the union of the two figures and never the cells that neither covers. The whole
grid as a single object that lists all of its empty cells gives every training
output, but that list is the whole grid once more, and its rule states no
relation between objects. The objects are therefore the two figures and the
wall, listed from left to right, each figure with all the cells of its panel,
whether or not they touch, and nothing finer is needed. The class takes no
`kind`. It takes `x`, `y`, `width`, `height`, `orientation`, and `volume`, then
`holes` as its only descriptive property: the `[column, row]` places of the
cells that a figure leaves empty in its panel, in reading order. The wall leaves
no cell of its column empty, so its list is empty. The class takes no color,
panel, or canvas size. The places are counted from the corner of the grid, like
`x` and `y`, so an implementation describes a figure where it stands, as in
`dataset.94f9d214.json`. In the first training pair,
`od1c9ce6c6a03 is Object(x=4, y=0, width=3, height=5, orientation=0, volume=11, holes=[[6, 1], [6, 2], [5, 3], [6, 3]])`
is the right figure, and
`ofbe355dad09f is Object(x=3, y=0, width=1, height=5, orientation=0, volume=5, holes=[])`
is the wall beside it. `dataset.f2829549.json` counts the places from the corner
of each figure's own panel, which leaves it to the descriptions how the panels
meet: the same rules would fit a grid whose right panel folds over the wall, if
its columns were counted from the right. Here the rules say that it slides.

The rules decide the kind from the volume, the holes, and the width, in the
statement that the paragraphs on kinds above show for `dataset.f2829549.json`.
`l9100`, a single shape, is a figure, and `l8001`, a line, is the wall. The
transformation is one `if $Object.kind is l9100:` with an `else`. Its first
statement,
`$Object.holes is $Object.holes@first.map(hole => [hole[0] % ((canvas_width + 1) / 2), hole[1]])`,
lays the right panel over the left one: the holes of the right figure move left
by a panel and the wall, and those of the left figure stay. Holes of the right
figure that are counted from the corner of its own panel stay as well, so they
give the same output. The second statement introduces `points` as
`those hole in $Object.holes: all figure in Object if figure.kind is l9100: hole in figure.holes`,
the holes that every figure has. The other two datasets say the same with
`filter` and `includes`. Here it is one sentence without a callback: `those` of
[NUC 228](../docs/nuc-0228.md) lists the holes that meet the condition, the
guard of [NUC 206](../docs/nuc-0206.md) passes over the wall, whose empty list
would leave no hole shared, and `in` of [NUC 97](../docs/nuc-0097.md) looks a
hole up in a list. The case then introduces `fill_color` as 8, and sets `x`,
`y`, `width`, and `height` to the bounding box of `points` and `volume` to their
number. It tells neither figure from the other, because both play the same part:
their output states differ only in `id` and `holes`, and they share one output
mask. The `else` holds `$Object.volume is 0` and leaves every other object no
cell, so neither the wall nor an `unknown` object is drawn. A second `if` would
only repeat the first condition negated. The rules create three properties,
`kind`, `points`, and `fill_color`, leave only `orientation` unchanged, and give
the same states in every order of the rules and of the objects, with the rules
declared before or after them. Native snapshots start with the pair's
`canvas_width` and `canvas_height`, and output snapshots are captured with all
of the same pair's implementations together, followed by `Object[:]`. Input
masks retain each pair's full-size input canvas and output masks the complete
output, each padded with `0` outside the figure, the wall, or the shared space.
The wall's output mask is empty, and merging the masks reproduces each pair's
input and output. The wall's box is 5 by 1, rows by columns, at `x` 3 in every
pair, and each figure's box is its whole panel, 5 by 3, except that of the left
figure of the second training pair, 4 by 3 at `y` 1. The shared spaces have 2,
2, 6, 6, and 2 cells in the training pairs and 4 in the test pair.
`output_canvas` is `FIT`, because each output is one panel, smaller than the
input canvas that `EXACT` keeps. `FIT` crops the composed canvas to the shared
space, though, which reaches all four edges of the panel only in the third
training pair and the test pair, so neither mode frames the other four outputs,
as in `dataset.0520fde7.json`. Orientation is 0 in both states, because the wall
is a vertical line without a head and every figure is a pattern, neither a line,
a corner, nor a chevron. No rule derives a direction for the shared space,
although the shape convention would read its two cells in the first, second, and
fifth training pairs as a horizontal line, 90. The objects, the deciding
properties, the rules, and the canvas mode were fixed from the training pairs
before the test pair was read, and the same rules annotate it. The kinds are
bare words and the class has no default, so the message of the validation rule
is the dataset's only quote.

The validation rule, that of `dataset.f2829549.json`, follows the rule that
decides the kind and requires every object to be the wall, or a figure whose
cells and holes fill a panel. An object that is neither would drop out unnoticed
and leave the holes of the other figure as the output. The rule refuses nothing
where no object fits the canvas, which spares the solver's synthesized copies:
those of all five training pairs stand on a canvas of 10 columns by 6 rows,
which has no middle column, so every copy stays `unknown` and none is drawn. A
copy whose holes are listed for four columns of that canvas can count as a
figure by chance, and then the rule refuses the copies beside it. That happens
in three of the five pairs, and one pair is all the solver needs. Offline, the
rules were run on 2,500 random divisions of the training grids into objects, 500
of each grid, with each object described by its own cells. They refuse 1,971 and
draw nothing for 529, and none gives a wrong picture, against 1,961 without the
validation rule. The rules were also run on 1,254 descriptions of the fifteen
training objects with something wrong: a number, the orientation, or the holes,
two numbers swapped, one property left out, a kind named, the canvas given as
the box, or an object left out, described twice, cut into its pieces, or joined
with another. They refuse 524, of which 218 pass the solver's measuring, and 598
still give the right output, among them all 105 with a wrong orientation, which
no rule reads, and those whose holes are counted from the corner of the panel.
Another 19 draw nothing. The other 113 give a wrong picture, against 466 without
the validation rule: 9 leave out a figure, and 104 list as many holes as they
should but in wrong places, such as a covered cell in place of a hole, the same
hole twice, or, for one figure only, `[row, column]` places or places counted
from 1. The rules hold only the number of holes against the measured volume, so
they cannot notice these. Of these 132 descriptions, `agentic` notices all but 3
on the training pairs, with its training checks. In those 3 a covered cell
stands in place of a hole, and the shared space keeps its box and its volume.
The test input has no output to compare with, so there it would miss any hole in
a wrong place.

`dataset.1e0a9b12.json` annotates the three original training pairs from
`data\training\1e0a9b12.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.1e0a9b12.json`, seventeen column instances in
total, four in each training pair and five in the test pair. Every input and
output retains its original canvas, 4 by 4, 6 by 6, and twice 5 by 5, cell for
cell. In each output the colored cells have fallen straight down, and the gaps
between them have closed. The whole picture falls short as an object, because
its box and volume do not say how many cells each column has. A group of
touching cells falls short too: in the second training pair the 7s stay while
the 8 beside them falls, and two 8s that do not touch end as one pile. So each
object is one column with all its colored cells, one to three in these pairs.
Each column here has a color of its own, but the fall does not depend on it, so
the class asks for none.

One `if` turns a column into a solid pile on the bottom row:

```nuc
if $Object.kind is l9622:
    $Object.height is $Object.volume
    $Object.y is canvas_height - $Object.height
else:
    $Object.volume is 0
```

The first statement closes the gaps, and the second sets the pile on the bottom
row. A column that already lies there without a gap keeps its place and size, so
it needs no case of its own. The rules create only `kind`, and orientation is 0
in both states. The class and the output canvas, `EXACT`, are as in
`dataset.46442a0e.json`. The rules were fixed from the training pairs before the
test pair was read, and they annotate it unchanged.

The validation rule
`if $Object.kind is l9622 and not exactly 1 column in Object: column.x is $Object.x:`
requires an object to hold every cell of its column, because two parts of one
column would both fall to the bottom row. An object wider than a column is not
refused but left undrawn, because the solver's turned copies make a row of a
column.

`dataset.234bbc79.json` annotates the four original training pairs from
`data\training\234bbc79.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.234bbc79.json`, sixteen piece instances in
total, three in each training pair and four in the test pair. Every input
retains its original canvas, 3 by 9, rows by columns, in the first training pair
and 3 by 11 in the others, and every output its own, 3 by 7, 3 by 9, 3 by 9, 3
by 8, and 3 by 8, with their colors, positions, and zero cells. Each input shows
a chain that came apart: small pieces from left to right, one blank column
between neighbors, each of one color except for a gray cell, color 5, at every
end that faces another piece. Each output closes the chain. The first piece
stays, every other piece slides left and up or down until the two gray cells
that face each other lie side by side in one row, and the gray cells take the
color of their piece. That is how the grid reads as a whole, and the rules say
just that. The training pairs settle the rows: pieces pushed together in their
own rows give none of the four outputs, pieces with their top edges in line give
two, and pieces with their bottom edges in line three, while the gray cells give
all four. The columns leave a choice, because every training gap is one column
wide and every training chain starts in the first column. The rules close a gap
of any width and leave the first piece where it stands. The objects are the
pieces, listed from left to right, each a whole shape with its gray cells. The
whole grid as a single object would fall short, because its pieces move by
different distances, and nothing finer is needed, because a gray cell never
leaves its piece. The class takes no `kind`. It takes `x`, `y`, `width`,
`height`, `orientation`, and `volume`, then two descriptive properties:
`body_color`, the color of the piece's other cells, and `joints`, the
`[column, row]` places of its gray cells from left to right, counted from the
corner of the grid as `x` and `y` are, as in
`o47ae3926b90c is Object(x=3, y=1, width=2, height=2, orientation=45, volume=3, body_color=1, joints=[[3, 1], [4, 2]])`
for the middle piece of the first training pair. It takes no `color`, because
`agentic` compares a number of that name with the colors of the object's cells,
and a piece has two.

The rules decide the kind from the box and the joints, in the one statement that
the paragraphs on kinds above show. `l9100` is a single shape, as in
`dataset.746b3537.json`. One case, `if $Object.kind is l9100:`, closes the gaps.
Its first statement introduces `gaps` as
`Object.flatMap(piece => piece.joints).sortBy(joint => joint[0]).chunk(2).filter(gap => $Object.x@first >= gap[1][0])`.
`flatMap` of [NUC 41](../docs/nuc-0041.md) gathers the joints of all pieces,
`sortBy` of [NUC 105](../docs/nuc-0105.md) puts them in order from left to
right, and `chunk` of [NUC 184](../docs/nuc-0184.md) takes them two by two.
Because the outer ends of a chain have no joint, each two are the joints that
face each other across a gap. The filter keeps the gaps to the left of the
piece: none for the first piece of a pair, and
`[[[1, 0], [3, 0]], [[4, 2], [6, 1]], [[7, 0], [9, 0]]]` for the last piece of
the test pair. The next two statements add up these gaps.
`$Object.x is $Object.x@first - $Object.gaps.sum(gap => gap[1][0] - gap[0][0] - 1)`
moves the piece left by their blank columns, and
`$Object.y is $Object.y@first - $Object.gaps.sum(gap => gap[1][1] - gap[0][1])`
moves it up or down by the rows that their joints lie apart.
`$Object.color is $Object.body_color` introduces `color`, the one color that the
whole piece then has. A second case,
`if $Object.kind is l9100 and ($Object.width is 1 or $Object.height is 1):` with
the body `$Object.orientation is $Object.orientation@first % 180`, gives a line
its axis, because a gray end cell is no longer its head. No case leaves an
`unknown` object undrawn, because the validation rule refuses it. The rules
create three properties, `kind`, `gaps`, and `color`, and leave `width`,
`height`, `volume`, `body_color`, and `joints` unchanged, so `joints` still
names the places in the input. They give the same states in every order of the
rules and of the pieces, with the rules declared before or after them. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with all of the same pair's implementations together,
followed by `Object[:]`, because every piece reads the joints of the others.
Input masks retain each pair's full-size input canvas and output masks the
complete output, each padded with `0` outside the piece; merging them reproduces
each pair's input and output. The pieces have 3 to 5 cells in boxes 2 to 4
columns wide and 1 to 3 rows high, and no box changes its size. `output_canvas`
is `FIT`, because each output is as wide as its closed chain, narrower than the
input canvas that `EXACT` keeps. Each output also keeps the three rows of its
input. The chain of the test pair reaches all of them, so `FIT` frames that
output exactly, while it crops one blank row from each training output.
Orientation is the same in both states for all but two pieces: 135 for the four
corners with a full bottom row and a full right column, 45 for the six with a
full top row and a full right column, 90 for the line with a gray cell at both
ends, neither of which is its head, and 0 for the three stepped pieces, which
are neither lines, corners, nor chevrons. The other two are lines with a gray
cell at the left end alone. It is their head in the input, 270, and in the
output they are lines of one color, 90. The objects, the deciding properties,
the rules, and the canvas mode were fixed from the training pairs before the
test pair was read, and the same rules annotate it, although its chain has one
piece more than any training chain. The kinds are bare words and the class has
no default, so the message of the validation rule is the dataset's only quote.

The validation rule
`if $Object.kind is not l9100 or $Object.joints.length < count link in Object.sortBy(piece => piece.x@first).windows(2): link.includes($Object):`
follows the rule that decides the kind. `windows` of
[NUC 192](../docs/nuc-0192.md) lists every two neighbors from left to right, so
`count` gives the number of pieces beside the object, and the rule requires a
joint for each of them. The gaps depend on it: after a missing joint, every two
joints would come from two different gaps. It triggers
`throw 'Object {{$Object.id}} must have a joint in its first or last column for each object beside it'`.
The rule does not ask for the exact number, because the objects are created one
after another, and a piece whose neighbors are still missing has more joints
than neighbors. It holds for the solver's synthesized copies, which keep their
joints and their order from left to right; all twelve validate in the workbench.
Offline, the rules were run on 2,000 random divisions of the training grids into
objects, 500 of each grid, with each object described by its own cells. They
refuse 1,999, and the other one gives a wrong picture, as all 2,000 would
without the validation rule. The rules were also run on 1,124 descriptions of
the twelve training pieces with something wrong: a number, the color, the
orientation, or the joints, two numbers swapped, one property left out, a kind
named, the canvas given as the box, or a piece left out, described twice, joined
with another, or cut into parts. They refuse 538, of which 303 pass the solver's
measuring. Another 135 still give the right output, 96 of them with a wrong or
missing orientation. The other 451 give a wrong picture, against 943 without the
validation rule. `agentic` refuses 262 of these by measuring the cells, and its
training checks notice 57, even with the right output masks in every
description. Of the last 132, 120 give a wrong body color or none, which no
measured number contradicts, and 12 leave out the volume, which changes no
drawing. The rules refuse 75 of the 103 descriptions that put one joint in a
wrong place, because the box rules it out. The other 28 put it in the other row
of the box or at the other end of the piece. The training checks notice all of
these, but the test input has no output to compare with, so there such a joint
would misplace the rest of the chain.

`dataset.239be575.json` annotates the six original training pairs from
`data\training\239be575.json`, in order, followed by its two test pairs, in the
single canonical `dataset\dataset.239be575.json`, 43 figure instances in total,
4, 3, 4, 6, 7, and 5 in the training pairs and 8 and 6 in the test pairs. Every
input retains its original canvas of 5 to 8 rows and 5 to 7 columns, cell for
cell, and every output its single cell. Each input shows two 2 by 2 squares of
color 2 among scattered cells of color 8. The output is a cell of color 8 when
such cells link the two squares, and an empty cell when they do not.

Squares that are linked belong to one figure. So each object is a figure,
everything that hangs together edge to edge, whatever its colors, and nothing
finer is needed. To the numbers that the solver measures, the class adds
`square_count`, how many of the squares the figure holds, as in
`o1cd342f612a5 is Object(x=0, y=0, width=7, height=4, orientation=0, volume=15, square_count=2)`
for the linked figure of the second training pair. The rules turn a figure that
holds both squares into the output's one cell, with `fill_color` 8, and leave
every other figure no cell. They create `kind` and `fill_color`. `orientation`
stays the same, 90 for the two horizontal lines and 0 for every other figure.
The masks and the snapshots are as in `dataset.88a62173.json`. `output_canvas`
is `FIT`, because each output is smaller than its input.

In three training pairs and one test pair no figure holds both squares, so
nothing is drawn and every output mask is a single `0`. In other datasets only
use cases have such an output. `agentic` needs no change for it: `FIT` crops an
empty canvas to nothing, and the score crops the expected `0` to nothing too.

The training pairs leave open whether cells that touch only at a corner are
linked as well, and figures joined that way give the same eight outputs. The
dataset joins cells edge to edge because each linked training pair shows a link
that needs no corner, and none shows one that does. The objects, the kinds, and
the transformation were fixed from the training pairs before the test pairs were
read, and they annotate them unchanged.

The link lies in how a grid is divided into figures, so the validation rule asks
whether an object can be one figure at all:

```nuc
if $Object.volume@first < $Object.width@first + $Object.height@first + $Object.square_count - 1:
    throw 'Figure {{$Object.id}} has too few cells for one piece, joined edge to edge, with square_count {{$Object.square_count}}'
```

The bound is that of `dataset.67385a82.json`, and each full square among the
cells adds one to it. The rule replaced a check for more than two squares after
the test pairs had been read, because of a study of the training grids, and it
changes no state. Of 500 divisions of those grids into objects the rules refused
443, 14 missed the cell, and 7 drew one that does not belong, because a dense
object, such as the whole grid, has enough cells to pass. Of the 87 ways to
miscount the squares of one figure from 0 to 3, they refused 70, 9 missed the
cell, and 2 drew one that does not belong.

`dataset.25d8a9c8.json` annotates the four original training pairs from
`data\training\25d8a9c8.json`, in order, followed by its test pair, fifteen
row instances in total, three per pair. Every input and output retains its
original 3 by 3 canvas, colors, and positions, including the zero cells of
the outputs. Each input is three full-width rows stacked from top to bottom,
with no zero cell; each object is one row, 3 cells wide and 1 cell tall,
listed from top to bottom. Some rows hold a single color, and the others mix
two colors. Each output keeps every row in place: a row whose cells all share
one color becomes a solid color-5 bar, and every other row is cleared to the
background color 0, so seven rows become bars and eight are cleared. The
single-color rows are the top row of the first training input, the middle row
of the second, the middle and bottom rows of the third, the bottom row of the
fourth, and the top and bottom rows of the test input. Their colors, 4, 6, 4
and 9, and 1 in the training pairs, all turn 5, so the rule tests whether a
row is uniform, not which color it has. The training pairs alone also fit
reading each input as single-colored shapes and turning gray only the shapes
that are one row tall and as wide as the canvas; the rules judge whole rows
instead, the unit in which every output changes, since each output row is a
single color, a choice fixed from the training pairs before the test pair was
read. The class takes the optional `kind` first, then `x`, `y`, `width`,
`height`, `orientation`, and `volume`. `width` and `height`, the column and row
counts of the row's bounding box, and `volume`, the number of its nonzero
cells, are 3, 1, and 3 for every row. It then
takes `parts`, the colors of the row's cells from left to right, as
a list, such as `[4, 4, 4]` for the top row of the first training
input, as its only descriptive property, with no color, color count, or
canvas size, so no input property states whether the row is uniform.
Every implementation passes `kind=l3058` first for its row, as in
`kind=l3058, x=0, y=0, width=3, height=1, orientation=90, volume=3, parts=[4, 4, 4]`,
so no instance takes the default. One class-level
`if` block, `if $Object.kind is l3058:`, selects the rows with the comparison
`is` and holds both rules. Its first rule introduces `fill_color`, which is
absent before the rules run, as
`5 if $Object.parts.distinct().length is 1 else 0`, whose condition uses the
comparison `is` of [NUC 86](../docs/nuc-0086.md), the spelling of `==`: the
list query `distinct` of
[NUC 71](../docs/nuc-0071.md) keeps each of the row's colors once, so exactly
one kept color means the row is a single color, and the conditional
expression of [NUC 59](../docs/nuc-0059.md) gives such a row color 5 and
every other row the background color 0. Its second rule,
`$Object.volume is 0 if $Object.fill_color is 0 else $Object.volume@first`, empties a
cleared row and keeps a bar's 3 cells. The two rules share one block because
separate `if` rules with the same condition text replace each other, so a
second block headed `if $Object.kind is l3058:` would drop the first rule, and
no row would get `fill_color`. The guard reads the kind without an `@first`
anchor because no rule rewrites it. An object of any other kind, such as the
default `default` or an invented kind, matches no guard, so it gets no
`fill_color` and keeps its cells, and its output state equals its input
state. The rules create no other property and
leave `x`, `y`, `width`, `height`, `orientation`, and the kind unchanged, since
a row keeps its size whether it becomes a bar or is cleared, so each output
state adds only `fill_color` to its input state's keys. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and
output snapshots are captured with all of the same pair's implementations
together, followed by `Object[:]`. The kind `l3058` is a horizontal bar, as in
`dataset.e9afcf9a.json`, in both states. Input masks retain each pair's
full-size 3 by 3 input canvas and output masks the complete 3 by 3 output,
each padded with `0` outside its object, so a cleared row's output mask is all
zero; merging them reproduces each pair's input and output. `output_value.x`
and `output_value.y` record the bar's nonzero bounding-box origin. A cleared
row has no nonzero output cell, so these fields keep the row's unchanged
origin, as an erased output object keeps one in
[composition](#8-visualize-output-instance). `output_canvas` is `EXACT`
because each output keeps its input's canvas, including the cleared top or
bottom rows that `FIT` would crop from every training output. Orientation is
the direction each row points as a straight line of 3 cells. A row of exactly
two colors in which one end cell alone has its color has that cell as its head
and points toward it: 270 for the left end cells of `[2, 3, 3]`, `[7, 3, 3]`,
and `[3, 7, 7]`, and 90 for the right end cell of `[2, 2, 4]`. Every other
row, of one color or with its lone color in the middle cell, has no head and
takes the horizontal axis, 90. The rules leave `orientation` unchanged: each
bar keeps 90, and each cleared row, which has no output cell, keeps its input
orientation, 270 for three of the cleared rows and 90 for the other five. The
test pair follows the training pairs at the same level and is annotated by the
same rules. The guard's kind and the implementations' kinds are bare words, so
the class default `'default'` and the message of the validation rule below are
the dataset's only quotes.

The validation rule `if $Object.parts.length is not $Object.volume@first:`
requires one part per input cell: the fill rule reads the row's colors from
`parts`, a list that the solver cannot measure as it measures `volume`. The
check reads the input volume because the fill rule clears a mixed row. A row
with a part too few or too many triggers
`throw 'Object {{$Object.id}} must have one part per input cell'`.

`dataset.25ff71a9.json` annotates the four original training pairs from
`data\training\25ff71a9.json`, in order, followed by its two test pairs, six
figure instances in total, one per pair. Every training input and output
retains its original 3 by 3 canvas, colors, positions, and zero cells, and the
test pairs keep their original grids as well. Each training input holds one
figure, 3 cells of a single color that touch through edges; each object is
that whole figure, and zero cells are background. The first two figures are
full-width horizontal bars of color 1, 1 by 3, on the top row and on the
middle row; the third and fourth are L-shaped trominoes in a 2 by 2 box, of
color 1 in the canvas's top-left corner and of color 2 in its top-right
corner. Each output moves the whole figure down one row and keeps its shape,
color, and columns, so nothing else changes. The step is one row, not a fall
to the bottom edge: the first bar stops on the middle row above the empty
bottom row, and the 2-row-tall trominoes also move one row rather than their
height. Rolling the canvas's rows down with wraparound would also reproduce
every training output, because every training input's bottom row is empty; the
rules move the whole figure instead, the unit seen first, a choice fixed from
the training pairs before the test pairs were read. The class takes the
optional `kind` first, then the standard entries `x`, `y`, `width`, `height`,
`orientation`, and `volume`, and no descriptive property, with no color, cell
list, or canvas size, because the rule needs none: the figure's cells travel
unchanged in its masks. `width` and `height`, the column
and row counts of the figure's bounding box, are 3 and 1 for the bars and 2
and 2 for the trominoes, and `volume`, the number of its nonzero cells, is 3
for both. Every implementation passes `kind=l9100`, a single shape, as in
`kind=l9100, x=0, y=0, width=3, height=1, orientation=90, volume=3`
for the first training bar, so no instance takes the
default. One class-level rule, `if $Object.kind is l9100:`, selects the figures
of kind `l9100` with the comparison `is` of [NUC 86](../docs/nuc-0086.md) and
rewrites `y` in its body as `$Object.y@first + 1`, the row below the figure's
input origin, anchored with `@first` because the rule rewrites `y` itself. The
condition reads the kind without an `@first` anchor, because no rule rewrites
it. An object of any other kind, such as the default `default` or an invented
kind such as `l5555`, matches no guard, so no rule changes it, its output
state equals its input state, and the rules raise no error. The default
applies to no pair. Each training
grid holds a single figure and shows no relation between objects, so no
population operation appears; the class-level rule moves every figure of kind
`l9100` on its own. The rules create no property and leave `x`, `width`,
`height`, `orientation`, `volume`, and the kind unchanged, since the figure
moves without changing its size, so input and output states share the same
keys and differ only in `y`. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with the pair's implementation followed by `Object[:]`.
The kind `l9100` is a single shape, as in `dataset.28bf18c6.json` and
`dataset.6150a2bd.json`, in both states. Input masks retain each pair's
full-size input canvas and output masks the complete output, each padded with
`0` outside its figure; merging them reproduces each pair's input and output.
Each output state's `x`
and `y` give the nonzero bounding-box origin of its figure's output mask, and
its `width`, `height`, and `volume` that mask's box and number of nonzero
cells. The kinds of the guard and of the implementations are bare words,
so the class default `'default'` is the dataset's only quote.
`output_canvas` is `EXACT` because each training
output keeps its
input's 3 by 3 canvas, including the empty top row that `FIT` would crop from
every one of them. Orientation is the direction each figure points, the same
in both states because no figure turns: 90 for the bars, horizontal lines
without a head; 135 and 45 for the trominoes, corners that point toward their
vertex, the bottom-right cell of the third figure's box and the top-right cell
of the fourth's; and 0 for the test pairs' vertical 2-cell bar and single
cell. The test pairs follow the training pairs at the same level and are
annotated by the same rules.

`dataset.27a28665.json` annotates the seven original training pairs from
`data\training\27a28665.json`, in order, followed by its three test pairs
and, at the user's request, one synthesized use case with a block of unknown
shape, eleven block instances in total, one per pair. Every training input
retains its original 3 by 3 canvas, colors, positions, and zero cells, and
every training output its original 1 by 1 grid; the test pairs keep their
original grids as well, and the use case takes the same 3 by 3 and 1 by 1
canvases. Each training input holds one block of a single color, 5 cells that
touch through edges or corners, whose 3 by 3 bounding box spans the canvas;
each object is that whole block, and zero cells are background. The training
blocks take four shapes: a hollow diamond, the four edge cells around an empty
center, with its top-left corner filled, in colors 5 and 4 (the first and
sixth pairs); a diagonal cross, the center and the four corners, in colors 8
and 5 (the second and third); a square with a diagonal tail, a 2 by 2 square
in the top-right corner with one cell touching its bottom-left corner, in
colors 1 and 8 (the fourth and fifth); and an orthogonal cross, the center and
its four edge neighbors, in color 5 (the seventh). Each output is a single
cell whose color is the code of the block's shape, whatever the block's color:
1 for the hollow diamond, 2 for the diagonal cross, 3 for the square with a
tail, and 6 for the orthogonal cross. Three shapes appear in two colors with
the same code, so the color is ignored. No measure of the shape yields the
code: every block has 5 cells; both crosses keep every mirror and quarter-turn
symmetry of the canvas yet give 2 and 6; the hollow diamond and the square
with a tail each mirror only across one diagonal yet give 1 and 3; and their
3, 5, 2, and 1 edge-connected pieces do not order the codes. Each block is
therefore one instance whose kind names its shape, and the rules give each
kind its code. Since 24-Dec-2026 the rules also find the kind, so the class
takes no `kind`: it takes `x`, `y`,
`width`, `height`, `orientation`, and `volume`, then three counts of the
block's cells, `center_volume`, `corner_volume`, and `square_volume`, with no
color, parts list, or canvas size. `width` and `height` are the column and
row counts of the block's bounding box and `volume` the number of its nonzero
cells, 3, 3, and 5 in every pair. The three counts say where those cells lie:
`center_volume` is the number at the center of the block's box, 0 or 1,
`corner_volume` the number at the four corners of its box, and
`square_volume` the number that lie in a 2 by 2 square of the block's cells.
They are 0, 1, and 0 for the hollow diamond, 1, 4, and 0 for the diagonal
cross, 1, 2, and 4 for the square with a tail, and 1, 0, and 0 for the
orthogonal cross. The solver measures none of them, they read the block's own
box rather than the canvas, and no turn or mirror changes them. No
implementation names a kind: the first training input is
`o3fc7d6382a47 is Object(x=0, y=0, width=3, height=3, orientation=0, volume=5, center_volume=0, corner_volume=1, square_volume=0)`.
The input state says where the block's cells lie, and no input property
names the shape or the code. One class serves every shape because the solver
reads output states with `Object[:]`, which lists no instance of a subclass.
Kinds identify the geometry:
`l4262` is the hollow diamond with a filled corner and `l3743` the square with
a diagonal tail, while `l2404` is a diagonal cross and `l1707` an orthogonal
cross, the two crosses that `dataset.0ca9ddb6.json` draws around its points.
A block that shows none of these four shapes, under any turn or mirror, is a
block of unknown shape, of the kind `unknown`. Every block of the
ten original pairs takes one of the four shapes, so the use case, the
dataset's last pair, shows one: a T of five color-5 cells, the full top row
and the two cells below its middle, which has its center filled, no 2 by 2
square, and only two corners, counts of 1, 2, and 0 that none of the four
shapes gives. Its implementation is
`ocea1436b7283 is Object(x=0, y=0, width=3, height=3, orientation=0, volume=5, center_volume=1, corner_volume=2, square_volume=0)`,
and its output is the single background cell `[[0]]`.
Six rules open the declarations since 24-Dec-2026, the second step of the
user's idea to verify a description without its pixels: the model says what
a block has, the rules decide what it is, and the kind they find must fit
what the solver measures. The first rule is the fallback
`$Object.kind is unknown`. Four selections follow, one for each shape, each a
class-level `if` that reads the three counts and assigns the kind, as
`if $Object.center_volume is 1 and $Object.corner_volume is 2 and $Object.square_volume is 4:`
sets `$Object.kind is l3743`. A selection overrides the fallback where its
counts fit, so a block with a shape's counts takes that shape's kind, and
every other block, the T among them, keeps `unknown`. The sixth rule is the
kind validation,
`if $Object.kind is not unknown and ($Object.width@first is not 3 or $Object.height@first is not 3 or $Object.volume@first is not 5):`,
which throws
`'Block {{$Object.id}} of kind {{$Object.kind}} must have five cells in a 3 by 3 box'`:
a block whose counts are a shape's while its cells are not five in a 3 by 3
box is refused with its ID and the kind that the rules found, and Nucleoid
rolls the instance back. A block that stays `unknown` claims no shape, so the
validation leaves it alone.
Of the 322 patterns whose box is the 3 by 3 canvas, 44 give the counts of one
of the four shapes: the 10 turns and mirrors of the shapes themselves, which
take their kinds, and 34 patterns of 3, 4, 6, or 7 cells, which the
validation refuses. The other 278 stay `unknown`. The four kind definitions
of the first step, which named the kind in the implementation and threw when
its counts were another kind's, accepted all 44 under the kind whose counts
they give.
A wrong answer is not refused, because nothing contradicts the counts. On the
ten original blocks, each of the 47 descriptions with one count off by one
leaves the block `unknown`, and each of the 30 with another shape's counts
selects that shape, where the definitions refused all 77. In turn each of the
20 descriptions with a volume of 4 or 6, and each of the 20 with a box one
cell narrower or lower, is refused, where the definitions refused none.
Two unconditional class-level rules shrink the block to the output point's
size, `width` 1 and `height` 1, and no later rule changes the selected `kind`:
at the user's request, each output state carries its block's kind, so the
kind names the shape whose code the point shows, `unknown` for the use case,
while `width` and `height` give the point's own 1 by 1 size. Five `if` cases
then introduce a second property, `fill_color`, which like `kind` is absent
before the rules run. Each case
selects the blocks of one kind with the comparison `is` of
[NUC 86](../docs/nuc-0086.md) and gives their point that kind's code, so each
code is stated once: `if $Object.kind is l4262:` sets `$Object.fill_color is 1`,
and the cases for `l2404`, `l3743`, and `l1707` set 2, 3, and 6. The fifth
case, `if $Object.kind is unknown:`, gives a block of unknown shape the
background color 0, which the use case's point takes. The conditions read the
live kind, the one that the selections left: anchored with `@first` they
would read the fallback's `unknown` and give every point color 0. The states
are the same wherever the validation and the transformation rules stand
among the declarations, and whether the instances come before or after them;
only the fallback must precede the selections. Every block takes one of the
five kinds, so every point gets a `fill_color`, and a kind that an
implementation names anyway, such as `kind=l1707`, is overwritten by the
rules. `unknown` applies only to the use case.
`$Object.volume is 0 if $Object.fill_color is 0 else $Object.width * $Object.height`, a
conditional expression of [NUC 59](../docs/nuc-0059.md) whose condition uses
the comparison `is`, counts a colored point's single cell and gives a point of
color 0 none, as `dataset.25d8a9c8.json` empties a cleared row: such a point
has the `volume` 0 that `Matrix.measure` counts in its all-zero output mask,
and it keeps its `x`, `y`, and 1 by 1 `width` and `height`, as an erased
output object keeps its explicit position in
[composition](#8-visualize-output-instance).
No mask measures 1 by 1 without a cell, so the solver's synthesis, which keeps
a synthesized instance only when its drawn output mask measures the state's
`x`, `y`, `width`, `height`, and `volume`, rejects every turned block of kind
`unknown`, whatever the model draws for it.
The rules create no other properties, so each output state of the eleven
pairs adds only `kind` and `fill_color` to its input state's keys, and they
leave `x` and
`y` unchanged because the point sits at the block's origin, 0 and 0 in every
pair. The training pairs show each shape in one orientation
only, so they leave open whether a turn changes its code, while the solver's
synthesis turns training blocks a quarter turn clockwise, so turned blocks
reach the rules in every run. A kind names the block's geometry whatever its
turn, and the orientation carries the turn, as the trominoes of
`dataset.25ff71a9.json` share `l9100` at 135 and 45 and the genesis corners
keep `l6747` at every orientation. A turned hollow diamond therefore stays
`l4262`, with its filled corner at the top right after a quarter turn, and a
turned square with a tail stays `l3743`, with its square at the bottom right
and its tail at the top left; each takes the turn as its orientation, 90 after
a quarter turn, and keeps its shape's code. The crosses look the same after
any quarter turn, so they keep `l2404` and `l1707` at orientation 0. The four
shape cases thus hold one code per shape, the four that the training pairs
show, and none per turn. A turned or mirrored block keeps its three counts as
well, so the rules select the same kind for it.
Native snapshots start with the pair's
`canvas_width` and `canvas_height`, and output snapshots are captured with the
pair's implementation followed by `Object[:]`. Input masks retain each pair's
full-size input canvas, and output masks the complete output; merging them
reproduces each pair's input and output. In each original pair, the output
mask's nonzero bounding box, the single cell at 0 and 0, equals the output
state's `x`, `y`, `width`, and `height`, and each mask's number of nonzero
cells, 5 in the input and 1 in the output, equals its state's `volume`. The
use case's output mask, `[[0]]`, has no nonzero cell, so its state, with
`fill_color` 0 and `volume` 0, records the point's explicit 1 by 1 box at the
origin. The kinds of the selections, of the validation, and of the cases are
bare words, `unknown` included, and the class has no default, so the
validation's message is the dataset's only quote.
`output_canvas` is `FIT` because each training output is cropped to its single
cell instead of keeping the 3 by 3 input canvas. The solver's `FIT` crop,
`Matrix.frame`, turns a composed grid without a nonzero cell into an empty
grid, so for the use case it would compose `[]`, where the pair records the
single background cell `[[0]]`. Orientation is 0 in both states of every
pair, because each block, the use case's T included, reads 0 by the shape
convention, being neither a line, a corner, nor a chevron, no block is turned,
and the rules leave `orientation` unchanged, so each point keeps 0. The test
pairs follow the training pairs at the same level, and the use case follows
the test pairs, all annotated by the same rules.

`dataset.28bf18c6.json` annotates the three original training pairs from
`data\training\28bf18c6.json`, followed by its test pair, one shape instance
per pair, four in total. Every input retains its original 8 by 8 canvas and
3 by 3 shape, including its color and position. Each
shape is left-right asymmetric, so the pairs distinguish repeating from
mirroring. Each output places two copies of the shape's crop side by side on a
new canvas twice as wide as the crop: the original 3 by 6 output. The class
takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, `volume`, and `color`. `width` and `height` are the column
and row counts of the input mask's nonzero bounding box, and `volume` is
the number of its nonzero cells. Every implementation passes `kind=l9100`
first and `width=3, height=3` right after `y`, as in
`kind=l9100, x=1, y=1, width=3, height=3, orientation=0, volume=6, color=8`
for the first training input, so no instance takes the default. One
class-level `if` block holds every rule and selects the shapes by their kind,
`if $Object.kind is l9100:`, with the comparison `is` of
[NUC 86](../docs/nuc-0086.md); the condition reads the live kind, which never
changes, because no rule assigns `kind`, so each shape keeps its input kind in
its output. The
block holds for every selected shape, whatever its `color`: it introduces
`repeat_count` (2, the total number of copies) and `repeat_direction`
(`right`), which are absent before the rules run, rewrites `width` as
`$Object.width@first * $Object.repeat_count`, 6 columns, because the copies side by
side make the repeated shape that many times as wide as the input shape while
its `height` stays 3, multiplies its cells the same way with
`$Object.volume is $Object.volume@first * $Object.repeat_count`, and moves `x` and `y`
to the output origin 0. Each output state's `width` and `height` are therefore
the repeated shape's bounding box, the whole 3 by 6 output, and its `volume`
the output's number of nonzero cells. The six rules share one block because
separate `if` rules with the same condition text replace each other, so six
blocks headed `if $Object.kind is l9100:` would keep only the last rule. An
object of any other kind, such as the default `default` or an invented kind
such as `l5555`, matches no guard, so no rule changes it, its output state
equals its input state, and the rules raise no error. The default applies to
no pair. Kinds identify the geometry: `l9100` is a single shape, which keeps
that kind when it is repeated side by side. Input
masks retain each pair's input canvas and output masks its output canvas, and
each output mask's nonzero bounding box and number of nonzero cells equal its
output state's. The kinds of the guard, the rules, and the implementations are
bare words, so the class default `'default'` is the dataset's only quote.
Orientation is 0 in both states because the shapes are not rotated.
The test pair follows the training pairs at the same level and is annotated
by the same rules.

`dataset.29c11459.json` annotates the two original training pairs from
`data\training\29c11459.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.29c11459.json`, four row instances in total,
one in each training pair and two in the test pair. Every input and output
retains its original canvas of 5 rows and 11 columns, cell for cell. Each input
shows rows that are empty but for a cell at either end, in two colors. In the
output each color runs from its end to the middle of the row, and the cell in
the very middle has color 5.

The training pairs settle this for a row like theirs: of 1,872 ways to give its
cells to the two colors and a third one, no other gives both outputs. But both
rows run from edge to edge of a grid of one size, so the middle could also be
that of the grid. The rules take the middle between the two ends, which moves
with them. They take 5 as a color, although it is also the number of rows in
both pairs.

Each object is a whole row, which the output shows as one line, so nothing finer
is needed. As two objects, the ends would both claim the middle cell, and no
rule could refuse one without its partner, because the first of two is alone as
well until the second is constructed. The class, the masks, and the snapshots
are as in `dataset.62c24649.json`. One `if $Object.kind is l7019:` draws the
line:

```nuc
$Object.extension_direction is inward
$Object.midpoint_color is 5
$Object.orientation is 90 if $Object.height is 1 else 0
$Object.volume is $Object.width * $Object.height
```

`inward`, the counterpart of `outward` in `dataset.49d1d64f.json`, says that the
two colors run toward each other, `midpoint_color` colors the one cell between
them, and the volume says that no cell stays empty. The box tells where that
cell lies, and so how far each color runs. `orientation` is stated because two
cells with a gap between them point nowhere, as in `dataset.44f52bb0.json`,
while a full row is a line at 90. The rules create `kind`,
`extension_direction`, and `midpoint_color`, and give the same states in every
order. They were fixed from the training pairs before the test pair was read,
and they annotate it unchanged. `output_canvas` is `EXACT`.

The validation rule, `if $Object.kind is not l7019:`, asks for both ends and a
middle cell, and its message is the dataset's only quote. The solver's
`components` finds each end by itself, and without the rule its workbench
accepted the two ends unchanged as the answer for a row described that way.
Offline, the rules refused 340 of 542 wrong descriptions, 140 still gave the
right output, and `agentic` notices the other 62. In made-up grids with two or
three such rows, five of 496 divisions passed with a wrong output: each took the
ends of two rows for two columns. A rule for rows alone would refuse them, but
also the solver's synthesized copies, which stand upright. Both copies validate,
as the training outputs turned alike.

`dataset.2dee498d.json` annotates the three original training pairs from
`data\training\2dee498d.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.2dee498d.json`, twelve tile instances in
total, three per pair. The inputs retain their original canvases of 3 by 9, 4 by
12, 2 by 6, and 5 by 15, rows by columns, and the outputs theirs of 3 by 3, 4 by
4, 2 by 2, and 5 by 5, cell for cell. Each input is a strip of three square
tiles side by side, and the output is the tile that the strip both begins and
ends with. The middle tile is the same again, except in the first training pair,
where it is the mirror image of the other two.

The figure seen first is the whole strip. As one object it could keep a third of
its width and of its volume, which reproduces all three training pairs. But no
number of a strip says that it shows anything again, and in the first training
pair, where one tile is unlike the others, such a rule could not say which of
them the output shows, or why. The objects are therefore the three tiles, listed
from left to right, each a whole figure. The class with its `parts`, the rule
for the volume, the masks, and the snapshots are as in `dataset.7b7f7511.json`,
and the paragraphs on kinds above show how the rules find the tile that stays.
They leave it where it is, at the output's origin, create one property, `kind`,
and give the same states in every order of the tiles and of the rules.

The pairs do not say what the output would be if a strip ended with another tile
than its first: the first tile, the last one, and the one shown most often fit
them equally well. The rules take a tile only where these readings agree, and
the validation rule refuses any other strip:

```nuc
if $Object.kind is unknown and Object.sum(tile => tile.width) >= canvas_width:
    throw 'Tile {{$Object.id}} must be shown again at the end of its strip'
```

It waits until the tiles are as wide together as the strip, because the first
one is `unknown` until the last one is there. Offline, the rules refuse 1,024 of
1,048 divisions of the training grids into objects, and the other 24, the
dataset's own among them, give the right output. Of 946 wrong descriptions of
the training tiles they refuse 381, and 522 still give the right output;
`agentic` notices the other 43 itself. None of the 484 with a mistake in
`parts`, which it does not measure, gives a wrong picture, because the first and
the last tile check each other.

`output_canvas` is `FIT`, because each output is one panel of its input, and the
tile reaches all four edges of its panel in every pair. `parts` leaves empty
cells out, so tiles that differ only in where these lie would count as alike.
Orientation is 0 in both states, because no tile is a line, a corner, or a
chevron, and none is turned. The rules were fixed from the training pairs before
the test pair was read, and they annotate it unchanged. The message of the
validation rule is the dataset's only quote.

`dataset.3428a4f5.json` annotates the four original training pairs from
`data\training\3428a4f5.json`, in order, followed by its two test pairs, in the
single canonical `dataset\dataset.3428a4f5.json`, eighteen instances in total,
three per pair. Every input retains its original canvas of 13 rows and 5
columns, and every output its original canvas of 6 rows and 5 columns, cell for
cell. Each input shows two pictures of color 2, one above and one below a line
of color 4 that fills the middle row. The output lays the two on each other and
paints color 3 every place where exactly one of them has a cell.

This is the change of `dataset.99b1bc43.json`, in larger panels. The training
pairs settle it: of 256 ways to turn or mirror the two panels and to paint a
place by which pictures have a cell there, no other gives even one of the four
outputs. They leave open other colors and sizes. The rules take pictures of any
color but 4, in panels of any size.

The objects are the upper picture, the line, and the lower picture, each picture
with all 9 to 21 cells on its side. The big picture, two whole pictures laid on
each other, falls short as in that dataset, so each object also lists its cells
in `points`. The case lays the pictures into the frame of the output, and one
statement about all objects says what each one draws:

```nuc
if $Object.kind is l9100:
    $Object.panel_points is $Object.points@first.map(point => [point[0], point[1] % Math.ceil(canvas_height / 2)])
    $Object.color is 3
else:
    $Object.panel_points is []

$Object.points is those point in $Object.panel_points: exactly 1 picture in Object: point in picture.panel_points
```

Each picture draws the places that it alone has, so its state lists its own
share of the output, and no cell is drawn twice. Five more statements take the
box and the volume from the list, as in `dataset.cf98881b.json`. The line, and a
picture that shares all its cells, draw nothing: their list is empty, their
volume 0, and their box `null`. `Math.ceil` changes nothing on 13 rows. It
serves the solver's synthesized copies, which stand on 14 and all validate.

The rules create `kind` and `panel_points`, keep the orientation, 90 for the
line and 0 for every picture, and give the same states in every order. They were
fixed from the training pairs before the test pairs were read, and they annotate
them unchanged. `output_canvas` is `FIT`, and in every pair the cells reach all
four edges of the output.

The validation rule asks for a picture on one side of the middle row, because
the case would lay one that crosses it on itself, and for one point per cell.
Its message is the dataset's only quote. Offline, it refused the 371 of 581
divisions of the training grids in which an object reaches across or into the
line, and all others gave the right output. Of 500 wrong descriptions the rules
refused 183, and 207 still gave the right output. Of the last 110, `agentic`
notices 4 on any input and 72 only by the output of a training pair. It misses
34, each with one point in a wrong place.

`dataset.3618c87e.json` annotates the three original training pairs from
`data\training\3618c87e.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.3618c87e.json`, eleven instances in total: two
in the first pair and three in each of the others. Every input and output
retains its original 5 by 5 canvas, colors, positions, and zero cells. Each
input shows a gray ground, color 5, that fills the bottom row and carries posts
of one cell, one post in the first training pair and two in every other pair. On
each post stands a cap, one cell of color 1. In each output every cap has fallen
through its post to the bottom row, where it takes the place of a gray cell. The
posts stay, and the cells that the caps left are empty. That is how the grid
reads as a whole, and the rules say just that. The objects are the ground with
its posts, as one figure, and each cap, listed in reading order, so the caps
come first. The whole grid as a single object would fall short: a part of it
stays while the others fall, and the state of one object cannot say which. All
caps as one region would fit the pairs too, because their posts are equally
high, but then the rules would say that the caps fall as one. The pairs give no
reason for that, and on a grid made up with posts of two heights such rules drew
a wrong picture without an error. The class takes no `kind`. It takes `x`, `y`,
`width`, `height`, `orientation`, and `volume`, then `color` as its only
descriptive property, with no number of caps, landing row, or canvas size, as in
`odf8d25198320 is Object(x=2, y=2, width=1, height=1, orientation=0, volume=1, color=1)`
and
`o058cb93c308c is Object(x=0, y=3, width=5, height=2, orientation=0, volume=6, color=5)`
for the cap and the ground of the first training pair. The rules decide the kind
from the color, in the first of the two statements that the paragraphs on kinds
above show: `l7544` is a cap, a single point as in `dataset.d037b0a7.json`, and
`l2425` is the ground with its posts, a kind of its own because no other dataset
has such a figure. The number of cells tells the two apart as well, but a post
described as an object of its own would then be a cap and fall. By its color it
is a second ground, which the rules refuse, and `agentic` compares the color
with the object's cells. One case, `if $Object.kind is l7544:`, sets a cap's `y`
to `canvas_height - 1`, the bottom row. A fall of two rows would fit the pairs
as well, but only because every post is one cell high. The next,
`if $Object.kind is l2425:`, holds the second of those statements and takes one
cell from the ground for each cap. The ground keeps its box, because its posts
and the rest of its bottom row still reach every edge. The last,
`if $Object.kind is not l7544 and $Object.kind is not l2425:` with the body
`$Object.volume is 0`, leaves every other object no cell, so it is not drawn. It
names both kinds instead of asking for `is unknown` because an object whose
implementation leaves the color out has the kind `null`. The rules create one
property, `kind`, and change only a cap's `y` and the ground's `volume`. They
give the same states in every order of the rules and of the instances, with the
rules declared before or after them. Native snapshots start with the pair's
`canvas_width` and `canvas_height`, and output snapshots are captured with all
of the pair's implementations together, followed by `Object[:]`, because the
ground counts its caps. Input masks retain each pair's full-size input canvas
and output masks the complete output, each padded with `0` outside its object.
The output mask of the ground leaves out the cells where the caps land, so no
two output masks share a cell, and merging the masks reproduces each pair's
input and output. `output_canvas` is `EXACT` because each output keeps its
input's canvas, including the empty rows at the top, which `FIT` would crop.
Orientation is 0 in both states: a cap is a point, and the ground is a pattern.
In the third training pair and the test pair, a post at its right end meets the
bottom row as a corner would, but the other post keeps the figure from being
one. The objects, the deciding property, the rules, and the canvas mode were
fixed from the training pairs before the test pair was read, and the same rules
annotate it. The kinds are bare words and the class has no default, so the
messages of the kind validation and the validation rule are the dataset's only
quotes.

The kind validation that the paragraphs above show requires a cap to be a single
cell. The validation rule
`if $Object.kind is l2425 and not exactly 1 ground in Object: ground.kind is l2425:`
requires a ground to be the only one on its canvas, because every ground gives
up a cell to every cap, so two grounds would give up two cells for one. It
triggers `throw 'Ground {{$Object.id}} must be the only ground on its canvas'`,
which names the ground that came second. Offline, the rules were run on all
3,711 divisions of the training grids into objects of one color each, described
by their own numbers. They give the right output for the three that leave every
figure whole and refuse the other 3,708. Without the validation rule, 1,954 of
these would get a wrong output without an error, and without the kind validation
the two that describe both caps as one. The rules were also run on 480
descriptions of the eight training objects with one thing wrong: a number, the
orientation, or the color, two numbers swapped, one property left out, a kind
named, the canvas given as the box, an object left out or described twice, or
two objects as one. They refuse 88: every cap with a wrong volume or without
one, every object in the color of the other kind, any two objects as one, and a
ground described twice. Another 113 still give the right output: the 64 with a
wrong orientation or without one, which no rule reads, the 25 caps with a wrong
row or without one, which fall to the bottom row from anywhere, and the 24 that
name a kind, which the rules decide themselves. The other 279 do not, and the
rules cannot notice them. `agentic` compares the numbers and the color with the
object's cells and refuses every wrong one, and its training checks find an
object that is left out, described twice, or has no color. On the test input it
also refuses an object without its column and a ground without its row, and one
without its width or height is still drawn right. What it lets pass there is a
left-out color, which leaves the object out of the output, and a left-out volume
of the ground, without which a ground drawn whole is not noticed. In the copies
that `agentic` synthesizes, the turned ground gives up as many cells as there
are caps, wherever the turned caps land. A copy of it that is drawn whole is
left out, and its pair passes with the caps.

`dataset.3aa6fb7a.json` annotates the two original training pairs from
`data\training\3aa6fb7a.json`, in order, followed by its test pair at the same
level, in the single canonical `dataset\dataset.3aa6fb7a.json`, nine
corner instances in total: two, three, and four per pair. These are the
genesis puzzle's own exact pairs; the four shared genesis datasets keep their
synthesized varieties unchanged, and this file adds no pair to them. Every
input and output retains its original 7 by 7 canvas, with its colors,
positions, and zero cells. Each input shows separate color-8 corners on a zero
background, none touching another even at a corner; each object is one whole
corner, three cells of a 2 by 2 box that meet at its vertex. Each output keeps
every corner in place and paints color 1 into the open cell of its box,
diagonally across from its vertex, completing a 2 by 2 square, as the inside
markers of `dataset.extension.json` do for its 3 by 3 corners. The class takes
the optional `kind` first, then `x`, `y`, `width`, `height`, `orientation`,
`volume`, and `color`. For every corner, `width` and `height` are the column
and row counts of its input mask's nonzero bounding box, 2 and 2, `volume` is
the number of its nonzero cells, 3, and `color` is 8. Each implementation
passes `kind=l6747` first and `width=2, height=2` right after `y`, as in
`kind=l6747, x=1, y=1, width=2, height=2, orientation=225, volume=3, color=8`
for the first training corner, so no instance takes the default. One
class-level `if` block holds every rule and selects the objects by their kind,
`if $Object.kind is l6747:`, with the comparison `is` of
[NUC 86](../docs/nuc-0086.md), with no color condition and no population
query, because every corner changes alike and independently of the others; the
condition reads the live kind, which never changes, because no rule assigns
`kind`. In the block,
`$Object.marker_color is 1` introduces `marker_color`, which is absent before the
rules run, and `$Object.volume is $Object.volume@first + 1` counts the marker's
cell, 4 in all. The two rules share one block because separate `if` rules
with the same condition text replace each other, so two blocks headed
`if $Object.kind is l6747:` would keep only the last rule. The marker fills
a cell of the corner's own box, so the rules leave `x`, `y`, `width`,
`height`, `orientation`, and `color` unchanged; each output state changes
only `volume`, keeps its input kind, and adds `marker_color` to its input
state's keys. An object of any other kind, such as the default `default` or
an invented kind such as `l5555`, matches no guard, so no rule changes it,
its output state equals its input state, and the rules raise no error. The
default applies to no pair. After `canvas_width` and `canvas_height`, run
the class and one implementation for an input snapshot. For output states,
run the class, all declarations and the pair's implementations together,
followed by `Object[:]`. Kinds identify the geometry: `l6747` is a corner,
as in `dataset.core.json` and `dataset.extension.json`, which keeps that
kind with its inside marker.
Input masks retain each pair's full 7 by 7 input canvas and output masks its
full 7 by 7 output, padded with `0` outside the object and its marker; merging
them reproduces each pair's input and output. The `output_x`/`output_y` fields
equal the input box's origin and `output_value.x`/`output_value.y`, and each
output state's `width` and `height` are the completed square's box.
`output_canvas` is `EXACT`, because every output keeps its input's 7 by
7 canvas. Each corner points toward its vertex, at 45 when the vertex is at
the top right of its box, 135 at the bottom right, 225 at the bottom left, and
315 at the top left, and keeps that orientation with its inside marker: the
training corners point at 225 and 45, and at 45, 225, and 135, and the test
corners at 45, 315, 225, and 135, so only the test pair has a corner at 315.
The declarations write their assignments with `is` and their kinds as bare
words, with no quoted string, and the implementations pass their kinds as
bare words too, so the class default `'default'` is the dataset's only quote.
The test pair follows the training pairs at the same level and is annotated
by the same rules.

The dataset has no validation rule. Until 22-Dec-2026 it required exactly one
free cell in each object's box,
`if $Object.width * $Object.height is not $Object.volume@first + 1:`. No rule
needs that: the marker takes one cell, and a corner of any size leaves at
least one free, as the 3 by 3 corners of `dataset.extension.json` show. Only
a block, a line or a point has none, and that is no corner. Without a kind
guard the check also threw for an object of another kind, which the rules
leave as it is.

`dataset.3ac3eb23.json` annotates the two original training pairs from
`data\training\3ac3eb23.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.3ac3eb23.json`, six point instances in total,
2, 1, and 3 per pair. Every input and output retains its original canvas of 6
rows and 10, 7, and 12 columns, cell for cell. Each input shows one to three
single cells in its top row, each in a color of its own. In the output each one
has grown into a checkered column in its color, three cells wide and down to the
lower edge: the cell itself, then the two places beside it one row lower, and so
on by turns.

The training pairs settle this. Of 33,824 patterns of up to five columns around
a cell that repeat every one, two, or three rows, no other gives both outputs.
The pairs leave open whether a column would begin at its cell or at the top
edge, whether it ends at the lower edge or after six rows, whether its pattern
follows the cell or a checkerboard fixed to the grid, and what becomes of a cell
at a side edge. In the rules each cell stays in its place as the first of its
column, which runs down from there until the grid cuts it off.

Each object is one of the cells, the figures seen first, and grows into a whole
column, so nothing finer is needed. But 38,430 figures share the box and the
volume of a training column, among them the same column upside down. One number,
like `parity` in `dataset.e9afcf9a.json`, would tell these two apart, but then
no rule would say that the column is checkered. So the rules list the columns of
the filled cells row by row, and take the box and the volume from that list:

```nuc
$Object.row_columns is ($Object.y..<canvas_height).map(row => those column in 0..<canvas_width: Math.abs(column - $Object.x@first) is (row - $Object.y) % 2)
$Object.x is min of $Object.row_columns.flat()
$Object.width is $Object.row_columns.flat().distinct().length
$Object.height is $Object.row_columns.length
$Object.volume is $Object.row_columns.flat().length
```

The first statement holds the whole transformation: from row `y` down, the
distance to the cell's own column is 0 and 1 by turns,
`[[1], [0, 2], [1], [0, 2], [1], [0, 2]]` for the first cell. The columns count
from the left edge of the grid, as `x` does. `orientation` stays 0, because a
pattern points nowhere. The class, the masks, the snapshots, and the output
canvas, `EXACT`, are as in `dataset.46442a0e.json`, and the last case is that of
`dataset.a3df8b1e.json`. The rules create `kind` and `row_columns`, and give the
same states in every order. They were fixed from the training pairs before the
test pair was read, and they annotate it unchanged.

The dataset has no validation rule, because each cell gets its column on its
own. Of two cells two columns apart, which no pair shows, the later column would
cover cells of the other. Offline, 99 of 243 descriptions of the training cells
with one thing wrong still gave the right output, and all but four of the others
are noticed on any input. Three of the four leave out the volume, and `agentic`
then refuses the drawn column. The fourth joins the two cells of the first pair,
the only other way to divide the training grids, and draws nothing. The solver's
synthesized copies of the cells only move, and each gets its column from its own
row down. Of a column that no learned pair shows, `agentic` measures only the
box and the volume, so it did not notice one drawn upside down. Only the list in
the state tells the two apart.

`dataset.3af2c5a8.json` annotates the three original training pairs from
`data\training\3af2c5a8.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.3af2c5a8.json`, four picture instances in
total, one per pair. Every input retains its original canvas of 3 rows and 4
columns and every output its original canvas of 6 rows and 8 columns, cell for
cell. Each input holds one drawing in a single color, with 4, 7, and 6 cells in
the training pairs and 4 in the test pair. Each output shows the input grid four
times, as in `dataset.62c24649.json`: as it is in the top left, and in every
other quarter as the mirror image of its neighbors over the edge between them.
The second and the third training pair each settle this alone, against the 4,095
other ways to turn or mirror the four copies. Each object is that whole drawing,
whether or not its cells touch, as in `dataset.8d5021e8.json`, and since it is
mirrored as one, no finer object is needed.

Every training drawing reaches the right and the bottom edge of its grid, so the
pairs leave open whether the mirror lines are those edges or the drawing's own.
The rules take the grid's, because only they explain a column of the first pair:
the drawing leaves the left column of its grid empty, and the output leaves its
last column empty, as the mirror image of a whole grid does. Offline, the rules
gave the right output for all 1,095 ways to divide the training drawings into
objects, and with mirror lines on each object's own edges they did so for 27.
The solver's synthesized copies of the second and the third drawing leave the
last column of their grids empty, so the two halves of their figures lie two
columns apart, as those grids' mirror images do.

The class, the masks, the snapshots, the kind `l9100`, and the output canvas,
`EXACT`, are those of `dataset.62c24649.json`, and so are the rules, which
create `kind` and `mirror_directions`, with one statement more, as in
`dataset.7fe24cdd.json`: `$Object.orientation is 0`. The third training drawing
is a corner at 315, but its four copies form a frame, which points nowhere. The
statement makes the output states right for all 4,095 outlines that such a grid
can hold, instead of 3,979. `orientation` is 0 in every other state. The figures
keep their `x` and `y` and are 8 columns wide and 6 rows high, except the first,
which starts in the second column and is 6 wide. Its output ends in an empty
column that neither mode frames, as an output of `dataset.8d5021e8.json` ends in
an empty row. The rules were fixed from the training pairs before the test pair
was read, and they annotate it unchanged. The code holds no quote.

The dataset has no validation rule, because its rules assume nothing that a
correctly measured object can break. Of 181 wrong descriptions of the training
drawings, 61 still give the right output: all 24 with a wrong or missing
orientation, which no rule reads, the 22 with too small a width or height, the
12 that name a kind, and the 3 that describe the drawing twice. Another 81 draw
nothing, and 37 state a wrong volume or none, which changes no drawing. The
other 2 start the first drawing at the left edge of its grid, which moves its
copies apart. `agentic` notices 127 of the 181 by measuring, these 2 among them,
and the 12 without a place or a size when it replays the training pairs.

`dataset.3c9b0459.json` annotates the four original training pairs from
`data\training\3c9b0459.json`, in order, followed by its test pair, five
mosaic instances in total, one per pair. Every input and output retains its
original 3 by 3 canvas, colors, and positions, and no grid has a zero cell.
Each input is one mosaic of 9 cells
that fills its canvas, in two or three colors: 1, 2, and 8; 2, 4, and 9; 5 and
8; and 2, 3, and 9 in the training pairs. Each object is that whole mosaic,
the figure seen first, whose 3 by 3 box spans the canvas from its origin, 0
and 0. Each output turns the whole mosaic a half turn, 180 degrees, so the
cell in row r and column c moves to row 2 - r and column 2 - c, and every
color keeps its cell count. The half turn is the only one of the square's
eight turns and mirrors, the identity included, that reproduces any training
pair: no training mosaic looks the same after a quarter turn, a half turn, a
mirror across either center line, or a flip across either diagonal. The class
takes the optional `kind` first, then the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, and no descriptive property, with no
color, parts list, or canvas size, because the rule needs none: the mosaic's
cells travel in its masks, and its turn is its orientation.
`width` and `height`, the column and row counts of the mosaic's bounding box,
and `volume`, the number of its nonzero cells, are 3, 3, and 9 for every
mosaic. Every implementation passes `kind=l9100`, a single shape,
for the five mosaics, as in
`kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9`
for the first training input, so no instance
takes the default. One class-level rule, `if $Object.kind is l9100:`, selects the
mosaics of kind `l9100` with the comparison `is` of
[NUC 86](../docs/nuc-0086.md) and rewrites `orientation` in its body as
`($Object.orientation@first + 180) % 360`, the half-turn rule of
`dataset.6150a2bd.json`, anchored with `@first` because the rule rewrites
`orientation` itself. The condition reads the kind without an `@first` anchor,
because no rule rewrites it. An object of any other kind, such as the default
`default` or an invented kind such as `l5555`, matches no guard, so no rule
changes it, its output state equals its input state, and the rules raise no
error. The default applies to no pair. The rules leave `x`
and `y` unchanged: a mosaic that fills its canvas keeps its box in place under
a half turn, whether about its own center or the canvas's. The two further
rules of `dataset.6150a2bd.json`, which move the box about the canvas center
as `canvas_width - $Object.x@first - $Object.width` and
`canvas_height - $Object.y@first - $Object.height`, would reproduce every training
output as well, but every training mosaic's `width` and `height` equal the
canvas's, so those rules would only return the input origin; the rules state
the half turn alone, a choice fixed from the training pairs before the test
pair was read. Each training grid holds a single mosaic and shows no relation
between objects, so no population operation appears. The rules create no
property and leave `x`, `y`, `width`, `height`, `volume`, and the kind
unchanged, since a turn changes the orientation alone, not the mosaic's size,
so input and output states share the same keys and differ only in
`orientation`. Native snapshots start
with the pair's `canvas_width` and `canvas_height`, and output snapshots are
captured with the pair's implementation followed by `Object[:]`. The kind `l9100`
is a single shape, as in `dataset.28bf18c6.json` and `dataset.6150a2bd.json`,
in both states. Input masks
retain each pair's full-size 3 by 3 input canvas and output masks the complete
3 by 3 output; with one mosaic per grid, each mask equals its pair's grid, and
merging them reproduces each pair's input and output. Each output state's `x`
and `y`, 0 and 0, give the nonzero bounding-box origin of its mosaic's output
mask, and its `width`, `height`, and `volume` that mask's box and number of
nonzero cells. The kinds of the guard and of the implementations are bare
words, so the class default `'default'` is the dataset's only quote.
`output_canvas` is `EXACT` because each
output keeps its input's 3
by 3 canvas; with no zero cell to crop, `FIT` would frame the same grids.
Orientation is 0 in every input state, where the mosaic is not turned, and
180 in every output state. The test pair follows the training pairs at the
same level and is annotated by the same rules.

`dataset.44f52bb0.json` annotates the six original training pairs from
`data\training\44f52bb0.json`, in order, followed by its two test pairs,
eight pattern instances in total, one per pair. Every input retains its
original 3 by 3 canvas, colors, positions, and zero cells, and every output
its original 1 by 1 grid. Each input holds one pattern of color-2 cells,
whether or not they touch; each object is that whole pattern, 5, 3, 6, 2, 4,
and 3 cells in the training pairs and 7 and 2 in the test pairs, and zero
cells are background. Each pattern's box starts at the canvas's left column,
and at its top row except in the fourth training pair and the second test
pair, where it starts one row down; the boxes are 3 by 3, 3 by 2, 3 by 3,
1 by 3, 2 by 3, 2 by 2, 3 by 3, and 2 by 1, rows by columns. Each output is a
single cell: color 1 when the pattern is left-right
mirror symmetric, the same after a flip across the vertical center line of
the canvas, and color 7 otherwise; the first, third, and fourth training
patterns are symmetric. No cell count separates the outputs: 5, 6, and 2
cells give 1, while 3, 4, and 3 cells give 7. Symmetry about the pattern
itself does not decide either: the fifth training input, a Z shape, is a half
turn of itself, and the sixth, an L shape, mirrors itself across a diagonal of
its own 2 by 2 box, yet both give 7. The third and fourth training pairs rule
out the canvas diagonals. The training pairs alone still fit a top-bottom
mirror, a half turn about the canvas center, and their combinations with the
left-right mirror, and, because every symmetric training pattern spans the
canvas's width, a left-right flip of the pattern's own box. The rules flip
across the canvas's center line, by the convention that mirror symmetry is
bilateral symmetry across the grid's vertical axis, a choice fixed from the
training pairs before the test pairs were read. The class takes the optional
`kind` first, then `x`, `y`, `width`, `height`, `orientation`, `volume` and
`points`. `width` and `height` are the column and row counts of the pattern's
box and `volume` the number of its nonzero cells. `points` gives the
`[column, row]` canvas position of each of the pattern's cells in reading
order, as a list, such as `[[0, 0], [2, 0], [1, 1], [0, 2], [2, 2]]` for the
first training input. It takes no color, canvas size, symmetry
flag, or output color, so no input property states the symmetry or the
answer; the rules read the canvas's width from the solver's
`canvas_width`, not the pattern's own `width`. Every implementation passes
`kind=l9100` for its pattern, so no instance takes the default. One
class-level `if` case, `if $Object.kind is l9100:`, selects these patterns.
Its rules shrink each to the output point's size, `width` 1 and `height` 1,
and introduce two properties, absent before the rules run.
`symmetric` is
`all point in $Object.points: $Object.points.includes([canvas_width - 1 - point[0], point[1]])`:
the mirror image of every point, in the same row and as far from the right
edge as the point is from the left edge, is also one of the points, which
holds exactly when the pattern equals its mirror image. The rule uses the
quantifier `all` of [NUC 62](../docs/nuc-0062.md), which states the claim of
`every` directly, and `includes`, which matches the mirrored `[column, row]`
list against the points with the deep equality of
[NUC 61](../docs/nuc-0061.md). `fill_color` is `1 if $Object.symmetric else 7`,
and `$Object.volume is $Object.width * $Object.height` counts the point's single cell.
The rules also move `x` and `y` to the output origin 0, which changes `y` in
the fourth training pair and the second test pair. The condition reads the live
kind, which never changes, because no rule assigns `kind`, so each pattern keeps
its input kind in its output.
All eight rules share
the one case because separate `if` rules with the same condition text replace
each other, as [Control Flow](../docs/README.md#8-control-flow) in the
language reference states, so a case per rule would keep only the last. A
pattern of any other kind, the default `default` or an invented
kind such as `l5555`, matches no case, so
the rules leave it unchanged and create no property on it. No rule
reads another object, so the case needs no exclusion of other kinds. Native
output snapshots are captured with the pair's implementation followed by
`Object[:]`. Kinds identify the geometry: `l9100` is a single shape, as in
`dataset.28bf18c6.json` and `dataset.017c7c7b.json`, which each pattern keeps as
its output point's kind. Input masks retain each pair's full-size, zero-padded
3 by 3 input canvas, and output masks the complete 1 by 1 output; merging
them reproduces each pair's input and output. `output_value.x` and
`output_value.y` record the cell's nonzero bounding-box origin, and
`output_value.width`/`output_value.height` equal its 1 by 1 size.
`output_canvas` is `FIT` because each output is cropped to its single cell
instead of keeping the 3 by 3 input canvas. Orientation
follows each state's own shape. In the inputs it is 45 for the sixth training
pattern, an L-shaped corner whose full top row and full right column meet at
the top-right vertex of its 2 by 2 box, toward which it points; 0 for the
second test pattern, a vertical line of one color with no head, by its axis;
and 0 for the other six patterns, which are neither lines, corners, nor
chevrons. Every output is a single point,
whose orientation is 0, so one more rule of the case sets `orientation` to 0,
replacing the corner's 45 in the sixth training pair. The test pairs follow
the training pairs at the same level and are annotated by the same rules.

The validation rule `if $Object.points.length is not $Object.volume@first:`
requires one point per input cell for the symmetry rule. The output volume
is one, so the check uses the input volume.

`dataset.46442a0e.json` annotates the three original training pairs from
`data\training\46442a0e.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.46442a0e.json`, four picture instances in
total, one per pair. Every input and output retains its original canvas, colors,
and positions: 2 by 2 in the first training input and 3 by 3 in the others, and
twice as many rows and columns in each output. Each input is one picture of two
or three colors that fills its square grid, without a zero cell. Each output
shows it four times around the grid's bottom-right corner: as it is in the top
left, and turned by one more quarter turn clockwise in the top right, the bottom
right, and the bottom left. The training pairs settle this. Of the 4,096 ways to
fill the four quarters with a turn or a mirror image of the picture, 256 give
the first output, 16 the second, and only this one the third, and it gives all
three. Each object is that whole picture, the figure seen first, and since it
turns as one, no finer object is needed. The class, the masks, and the snapshots
are as in `dataset.a416b8f3.json`, so an implementation states only the standard
entries, as in
`oae1ed8925763 is Object(x=0, y=0, width=3, height=3, orientation=0, volume=9)`
for the third training input.

The rules decide the kind from the place and the box, in the one statement that
the paragraphs on kinds above show. `l9100` is a single shape, as in that
dataset. One `if $Object.kind is l9100:` turns the picture into the figure that
the four pictures form. `$Object.orientations is [0, 90, 180, 270]` says how far
each of them is turned about the middle of the figure, clockwise from the top
left, under the name that `dataset.8e5a5113.json` uses. There the walls of the
input give the number of turns. Here nothing in the input does, so the rule
lists them. A figure that looks the same after every quarter turn has a square
box around its turning point, so one statement gives its size:
`$Object.width is 2 * max of [canvas_width - $Object.x@first, canvas_height - $Object.y@first]`
is twice the object's farther distance from the grid's bottom-right corner. The
height is the same, `x` and `y` set the box around that corner, and `volume`
counts the cells of all four pictures. The `else` leaves any other object no
cell, as in `dataset.1b2d62fb.json`. No pair holds one. For a picture that fills
its grid, twice its own width and height would say the same, but these
statements hold for any part of it as well. The rules create two properties,
`kind` and `orientations`. `x` and `y` come out at 0 again in every pair, and
`orientation` stays 0, because the figure as a whole is not turned.
`output_canvas` is `EXACT`: the composed canvas starts at the input's dimensions
and grows right and down to hold the figure. With no zero cell to crop, `FIT`
would frame the same grids. These choices were fixed from the training pairs
before the test pair was read, and the same rules annotate it. Only the `else`
came later, in place of a second `if`, and it changes no state. The code holds
no quote.

The dataset has no validation rule, because its rules assume nothing that a
correctly measured object can break. Each object turns on its own about the same
corner, so it does not matter how a grid is divided into objects. Offline, all
15 ways to divide the first training picture and 500 random ways to divide each
of the others gave the right output. So did every choice of the pictures' cells
with the rest left empty, 1,037 grids, and the pictures turned and set on wider
grids, 156 more. The rules were also run on 123 wrong descriptions of the three
pictures. Of these, 64 still give the right output: all 24 with a wrong or
missing orientation, which no rule reads, all 21 cuts, the 10 with too small a
width or height, the 6 that name a kind, and the 3 that describe the picture
twice. Another 28 draw nothing, among them all 16 with a wrong or missing `x` or
`y`. The other 31 state a wrong volume or none, which changes no drawing, and
`agentic` refuses the 28 wrong ones by measuring.

`dataset.496994bd.json` annotates the two original training pairs from
`data\training\496994bd.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.496994bd.json`, three stack instances in
total, one per pair. Every input and output retains its original canvas of 10
rows and 3, 5, or 6 columns, cell for cell. Each input shows horizontal bars,
each in one color and as wide as the grid, that lie on one another at the upper
edge. In the output this stack stays, and its mirror image lies at the lower
edge, so the grid reads the same from the bottom up as from the top down.

Of the 196 pictures that one more copy of a training stack gives, turned or
mirrored and laid anywhere on its grid, only the top-bottom mirror image and the
half turn, both at the lower edge, give an output. The pairs leave open which of
the two it is, because every row reads the same from both sides; the rules take
the mirror image, which keeps each cell in its column. The pairs also leave open
where the mirror line is for a stack that begins further down, and what becomes
of one higher than half of the grid.

Each object is that whole stack, the figure seen first, and since it is mirrored
as one, no finer object is needed. The class, the masks, the snapshots, the kind
`l9100`, and the output canvas, `EXACT`, are those of `dataset.f25ffba3.json`,
and so are the rules, with the halves of the grid traded and one statement less,
because the stack is the upper end of its figure and keeps its `y`:

```nuc
$Object.mirror_direction is down
$Object.height is canvas_height - 2 * $Object.y
$Object.orientation is 0
$Object.volume is 2 * $Object.volume@first
```

The stack and its mirror image do not touch here, and the new height says how
far apart they lie: the figure leaves as many rows free below as above. With the
direction and twice the cells, that settles every cell, and the colors are the
stack's own. `orientation` is stated because a stack of a single bar is a line
at 90, and two such lines point nowhere.

The mirror line is the middle of the grid, as there, which mirrors every part of
a stack to its place: offline, all 518 other divisions of the training stacks
that were tried gave the right output, and with the mirror images laid at the
lower edge instead, 127 did. An object that reaches past the middle stays
`unknown` and is not drawn, because its mirror image can name a second color for
a cell, as it did for 134 of 150 random stacks. So the solver's practice copy of
the second stack, five rows high once its bars stand upright, is not drawn,
while that of the first is mirrored downwards like the stack itself. With an odd
number of rows, the middle one stays empty.

The dataset has no validation rule, because its kind already asks for all that
the rules need. Of 286 wrong descriptions of the training stacks, 191 still give
the right output, 53 draw nothing, 38 give a wrong output, and 4 leave out the
column or the row. `agentic` notices 93 of these 95 by measuring, but not the
two without a height. The rules create `kind` and `mirror_direction` and give
the same states in any order. They were fixed from the training pairs before the
test pair was read, and they annotate it unchanged.

`dataset.49d1d64f.json` annotates the three exact original training pairs from
`data\training\49d1d64f.json`, in order, followed by its test pair at the same
level, in the single canonical `dataset\dataset.49d1d64f.json`, four picture
instances in total, one per pair. Every input retains its original canvas, 2 by
2, 2 by 3, and 3 by 3 in the training pairs and 3 by 2 in the test pair, rows by
columns, and every output its original 4 by 4, 4 by 5, 5 by 5, and 5 by 4
canvas, with their colors and positions. Each grid is one picture of four or
five colors, so each object is that whole picture, the figure seen first, and
its box is the whole canvas. The only zero cell of the inputs is the center of
the third one. Each output repeats the picture's four edges around it: the
picture reappears unchanged in the middle, with its top row once more above it,
its bottom row below it, and its left and right columns beside it, and the four
corners of this margin stay empty. Of the eight ways to turn and mirror a
picture, only the picture as it is stands in the middle of all three training
outputs, and only the edge next to it, no other row or column in either
direction, fits a side of the margin in all of them. The class takes no `kind`.
It takes only the standard entries `x`, `y`, `width`, `height`, `orientation`,
and `volume`, with no color, parts list, or canvas size, because the picture's
cells travel in its masks, as in
`o738ee73a14a6 is Object(x=0, y=0, width=2, height=2, orientation=0, volume=4)`
for the first training input. The rules decide the kind from the edges that the
transformation repeats.
`$Object.perimeter is 2 * ($Object.width@first + $Object.height@first)`
is the perimeter of the picture's box in cell sides. Four cells fewer lie on
the edges, because each corner cell has two of those sides, so a picture whose
edges have no empty cell has at least `$Object.perimeter - 4` cells. An object
with that many is of the kind `l9100`, a single shape, as in
`dataset.4c4377d9.json`. The training pictures have 4, 6, and 8 cells, exactly
as many as lie on their edges. The third, a ring around its empty center, is why
the rule does not ask for a filled box, as that dataset does, and `>=` leaves
the inside open because the transformation never touches it. One case,
`if $Object.kind is l9100:`, turns the picture into the figure with its margin.
`$Object.extension_direction is outward` says that the picture continues past
all four of its edges, where a line of `dataset.line.json` and a pattern of
`dataset.017c7c7b.json` continue past one. `width` and `height` grow by 2, and
`volume` by the perimeter, 8, 10, 12, and 10 cells, because the margin has one
cell for each cell side of it. The direction has to be stated: the canvas grows
by one cell on every side, so the figure starts in its top-left corner, as the
picture did, `x` and `y` stay 0, and without the direction the output state
would be that of a picture that grows only right and down. A last case,
`if $Object.kind is not l9100:` with the body `$Object.volume is 0`, leaves any
other object no cell, so it is not drawn. It asks for `is not l9100` instead of
`is unknown` because an implementation that leaves out the volume, the width, or
the height gives the kind `null`. No pair holds such an object. The rules create
three properties, `perimeter`, `kind`, and `extension_direction`, and leave `x`,
`y`, and `orientation` unchanged. They give the same states in every order,
declared before or after the instance. Native snapshots start with the pair's
`canvas_width` and `canvas_height`, and output snapshots are captured with the
pair's implementation followed by `Object[:]`. Input masks retain each pair's
full input canvas and output masks the complete output; with one object per
grid, each mask equals its pair's grid, and merging them reproduces each pair's
input and output. `output_canvas` is `EXACT`: the composed canvas starts at the
input's dimensions and grows to hold the figure; with a colored cell in every
outer row and column, `FIT` would frame the same grids. Orientation is 0 in both
states, because a picture is neither a line, a corner, nor a chevron and is not
turned. These choices were fixed from the training pairs before the test pair
was read, and the same rules annotate it. The kinds and the direction are bare
words and the class has no default, so the message of the validation rule is the
dataset's only quote.

The validation rule `if $Object.kind is l9100 and Object.length > 1:` follows
the rule that decides the kind and requires a picture to be the only object on
its canvas. The transformation repeats the edges of the grid, and a picture's
edges are the grid's only when the picture is the whole grid. The cells of a
grid, each described as a picture, would each gain a margin of their own and
overlap. A picture that is not alone triggers
`throw 'Picture {{$Object.id}} must be the only object on its canvas'`. The rule
opens with the kind because an `unknown` object is not drawn and overlaps
nothing. Offline, of all 4,355 ways to cut the three training pictures into two
or more objects, it refuses the 3,882 in which a part is of the kind, as every
single cell is, and the rules draw nothing of the other 473. Of the 330 parts of
a picture described without the rest, the rules draw 39, each a single cell, two
neighbors, or a 2 by 2 block, because no rule knows what is left out; `agentic`
reports the cells that no object covers. The kind rule counts cells and does not
know where they lie: a picture with a colored inside could miss a cell of an
edge and still be of the kind, and the rules would count too many cells for its
margin. A picture of one row or one column of three or more cells would stay
`unknown`, because its two long edges are the same cells. No pair holds either.

`dataset.4c4377d9.json` annotates the four exact original training pairs from
`data\training\4c4377d9.json`, in order, followed by its test pair at the same
level, in the single canonical `dataset\dataset.4c4377d9.json`, five block
instances in total, one per pair. Every input retains its original 3 by 4 canvas
and every output its original 6 by 4 canvas, rows by columns, with their colors
and positions. No cell is zero: each grid is one solid block of two colors, 9
and 5, 4 and 1, 9 and 4, and 3 and 5 in the training pairs and 4 and 9 in the
test pair, so each object is that whole block, the figure seen first, and its
box is the whole canvas. Each output sets the block under its top-bottom mirror
image: the input reappears unchanged in the bottom three rows, and its row r
reappears as row 2 - r, so the output reads the same from the bottom up as from
the top down. The block's own top edge is the mirror line, where
`dataset.6fa7a44f.json` mirrors a block across its bottom edge. Either half of
an output could be the block as it is, its top-bottom or left-right mirror
image, or its half turn. Of these 16 ways to stack two blocks, only this one
reproduces every training output. The fourth training pair alone also fits the
left-right mirror image above the block, because that block is a half turn of
itself. The class takes no `kind`. It takes only the standard entries `x`, `y`,
`width`, `height`, `orientation`, and `volume`, with no color, parts list, or
canvas size, because the block's cells travel in its masks. No implementation
names a kind, and all of them state the same numbers, as in
`ofe12332b8c02 is Object(x=0, y=0, width=4, height=3, orientation=0, volume=12)`
for the first training input. The rules decide the kind from what makes the grid
one figure: its cells fill its box, so its volume is its width times its height.
Such a block is of the kind `l9100`, a single shape, as in
`dataset.6fa7a44f.json` and `dataset.6d0aefbc.json`. The other figures that
these grids show are their two regions of one color. In the training pairs each
region leaves 2 to 7 cells of its box to the other, so a region stays `unknown`.
One case, `if $Object.kind is l9100:`, turns the block into the figure it forms
with its mirror image. `$Object.mirror_direction is up` says on which side the
mirror image lies, and `$Object.height is $Object.height@first * 2` and
`$Object.volume is $Object.volume@first * 2` count the figure's rows and cells.
The direction has to be stated: the canvas grows by the block's height and the
figure starts in its top row, so `x` and `y` stay 0, and without the direction
the output state would be that of a block whose mirror image lies below. A last
case, `if $Object.kind is not l9100:` with the body `$Object.volume is 0`,
leaves any other object no cell, so it is not drawn. It asks for `is not l9100`
instead of `is unknown` because an implementation that leaves out the volume,
the width, or the height gives the kind `null`. No pair holds such an object.
The rules create two properties, `kind` and `mirror_direction`, and leave `x`,
`y`, `width`, and `orientation` unchanged. They give the same states in every
order, declared before or after the instance. Native snapshots start with the
pair's `canvas_width` and `canvas_height`, and output snapshots are captured
with the pair's implementation followed by `Object[:]`. Input masks retain each
pair's full 3 by 4 input canvas and output masks the complete 6 by 4 output;
with one object per grid, each mask equals its pair's grid, and merging them
reproduces each pair's input and output. `output_canvas` is `EXACT`: the
composed canvas starts at the input's dimensions and grows down to hold the
figure, as in `dataset.6fa7a44f.json`; with no zero cell to crop, `FIT` would
frame the same grids. Orientation is 0 in both states, because a solid block is
neither a line, a corner, nor a chevron, and its mirror image is part of the
figure, not a turn. These choices were fixed from the training pairs before the
test pair was read. The test block is top-bottom symmetric, so its output is
also the block set twice, and the same rules annotate it. The kind and the
direction are bare words and the class has no default, so the message of the
validation rule is the dataset's only quote.

The validation rule `if $Object.kind is l9100 and Object.length > 1:` follows
the rule that decides the kind and requires a block to be the only object on its
canvas. A block doubles its height from its own top row, so its top edge is the
mirror line of the grid only when the block is the whole grid. The rows of a
grid, each described as a block, would each gain a mirror image of their own and
overlap. A block that is not alone triggers
`throw 'Block {{$Object.id}} must be the only object on its canvas'`. The rule
opens with the kind because an `unknown` object is not drawn and overlaps
nothing. Offline, it refuses all 3,163 ways to cut a 3 by 4 grid into two or
more rectangles. Of 1,000 random cuts into any sets of cells, it refuses the 542
in which a part fills its box, and the rules draw nothing of the other 458. A
rectangular part described without the rest of its grid passes, because no rule
knows what is left out; `agentic` reports the cells that no object covers.

`dataset.54d82841.json` annotates the three original training pairs from
`data\training\54d82841.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.54d82841.json`, eight arch instances in total:
two, one, two, and three. Every input and output retains its original canvas of
8 by 8, 5 by 5, 5 rows by 7 columns, and 7 rows by 11 columns, cell for cell.
Each input shows one to three arches above its lowest row, each in one color and
open at the bottom. In the output, each arch has a cell of color 4 in the lowest
row, in the column of its gap, and nothing else changes.

The training pairs settle this cell. Of 20,047,500 readings that were tried, 8
give all three outputs, and all of them color the same cells. They differ only
in how they name the column of the gap, which is also the middle column of an
arch, and the color, which is also one less than the number of an arch's cells.

The figure seen first is the arch, so each object is one whole arch, and nothing
finer is needed. In the third pair and in the test pair two arches touch at a
side, and only their colors tell them apart. The class has no property beyond
the standard ones. The masks and snapshots are as in `dataset.46442a0e.json`,
and `output_canvas` is `EXACT`. The first object is
`o0595741d695d is Object(x=1, y=0, width=3, height=2, orientation=0, volume=5)`.
One case, `if $Object.kind is l8734 and $Object.width is 3:`, adds the new cell:

```nuc
$Object.marker is [$Object.x + 1, canvas_height - 1]
$Object.marker_color is 4
$Object.height is canvas_height - $Object.y
$Object.volume is $Object.volume@first + 1
```

`marker` is its place, a column and a row counted from the corner of the grid,
and `marker_color` its color, as in `dataset.0ca9ddb6.json`. The box now reaches
down to the lowest row, and `volume` counts one cell more than the arch has, so
every other cell of the box is empty, the gap among them. The cells of the arch
keep their color. The rules create `kind`, `marker`, and `marker_color`, and the
three declarations give the same states in every order. They were fixed from the
training pairs before the test pair was read, and they annotate it unchanged.

An arch on its side keeps its kind and gets no new cell. No pair shows one, so
nothing tells whether its cell would lie in the lowest row or at the edge that
the arch opens to. The solver's practice copies turn every arch on its side, so
they are drawn as they are, and all of them validate.

The validation rule refuses an object that is not one whole arch, because the
rules give each object exactly one new cell. Its message is the dataset's only
quote. Offline, it refused 530 of 533 divisions of the training grids into
objects, and the other three, one object for each arch, gave the right output.
Without it, all 530 would have given a wrong one. Of 500 descriptions with one
thing wrong the rules refused 284, 94 still gave the right output, and `agentic`
notices the other 122 on any input.

`dataset.5582e5ca.json` annotates the three original training pairs from
`data\training\5582e5ca.json`, in order, followed by its test pair, four
block instances in total, one per pair. Every input and output retains its
original 3 by 3 canvas, colors, and positions, including the zero cell at the
bottom right of the first training input and of the test input. Each input
holds one multicolored block
whose nonzero cells are edge-connected across colors and whose 3 by 3 bounding
box spans the canvas; each object is that whole block, 8 or 9 cells, and zero
cells are background. Each output fills the block's whole 3 by 3 footprint,
zero cell included, with the color that has the most cells in the block: three
cells in every pair, a unique maximum, giving the colors 4, 9, 6, and 8. The
numerically largest color, 8, 9, 9, and 9, differs from the fill in the first
and third training pairs and the test pair, so the rules maximize a count, not
a color. The class takes the optional `kind` first, then the standard entries
`x`, `y`, `width`, `height`, `orientation`, and `volume`. `width` and
`height`, the column and row counts of the block's bounding box, are 3 and 3
for every block, with or without zero cells, while `volume`, the number of its
nonzero cells, is 8 with one zero cell and 9 without. It then takes `parts`, a
flat list of the block's nonzero cell colors in reading order, such as
`[4, 4, 8, 6, 4, 3, 6, 3]` for the first training input, as its only
descriptive property, with no other count, histogram, fill color, or canvas
size, so no input property names a color's count or the fill color.
Every implementation passes `kind=l9100` for its block, so no instance
takes the default. One class-level `if` case,
`if $Object.kind is l9100:`, selects the blocks of kind `l9100`, and the rules of
its body introduce one
property, `fill_color`, which is absent before the rules run, as
`mode of $Object.parts`.
That is the noun form of `$Object.parts.mode()`: the accepted list query `mode`
from [NUC 75](../docs/nuc-0075.md) returns the most frequent item of `parts`,
the color with the most cells, matching items as `distinct` does. On a tie,
which no pair has, `mode` returns the tied color that occurs first in `parts`,
the one whose first cell comes first in reading order.
`$Object.volume is $Object.width * $Object.height` counts the fill's 9 cells, also for
a block with a zero cell. The condition reads the live kind, which never
changes, because no rule assigns `kind`, so each block keeps its input kind in
its output. The two rules share
the one case because separate
`if` rules with the same condition text replace each other, as
[Control Flow](../docs/README.md#8-control-flow) in the language reference
states, so a case per rule would keep only the last. A block
of any other kind, the default `default` or an invented kind such as `l5555`,
matches no case, so the rules leave it unchanged and give it no `fill_color`.
No rule reads another object, so the case needs no exclusion of other kinds.
The rules create no other properties, so each output
state adds only `fill_color` to its input state's keys, and they leave `x` and
`y` unchanged because the fill starts at the block's origin, 0 and 0, and
`width` and `height` unchanged because the fill covers the block's 3 by 3
bounding box.
Native output snapshots are captured with the pair's implementation followed
by `Object[:]`. Kinds identify the geometry: `l9100` is a single shape, as in
`dataset.28bf18c6.json`, which each block keeps as its fill's kind.
Input masks retain each pair's full-size
3 by 3 input canvas, with zero cells padded `0`, and output masks the complete
3 by 3 output; merging them reproduces each pair's input and output.
`output_value.x` and `output_value.y` record the fill's nonzero
bounding-box origin. `output_canvas` is `EXACT` because
each output keeps its input's canvas. Orientation is 0 in both states because
no block is rotated and the fill is symmetric. The test pair follows the
training pairs at the same level and is annotated by the same rules.

The validation rule `if $Object.parts.length is not $Object.volume@first:`
requires one part per input cell: the fill color is the mode of `parts`, a
list that the solver cannot measure as it measures `volume`. The check reads
the input volume, not the volume of the filled box. A block with a part too
few or too many triggers
`throw 'Object {{$Object.id}} must have one part per input cell'`.

`dataset.6150a2bd.json` annotates the two original training pairs from
`data\training\6150a2bd.json`, in order, followed by its test pair, three
block instances in total, one per pair. Every input and output retains its
original 3 by 3 canvas, colors, positions, and zero cells. Each object is the
whole block of its grid's
nonzero cells, edge-connected across colors: 6, 4, and 6 cells of four, three,
and five colors, and zero cells are background. Each block's bounding box is
3 cells wide and 3, 2, and 3 cells tall. Each output turns its input
block a half turn about the canvas center, so the block keeps its colors and
cell count while it turns 180 degrees and its bounding box moves to the
opposite side of the canvas. The 3 by 3 boxes span the canvas and keep their
origin, 0 and 0, while the second training block's box moves down one row,
from the top two rows to the bottom two. Redrawing the turned block at its
input origin, a turn about its own center, would not reproduce that output.
The class takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, and `volume`, in that order, where `width` and `height` are the
column and row counts of the block's bounding box, the nonzero bounding box of
its input mask, and `volume` the number of its nonzero cells, with no color,
parts list, or canvas size; each implementation passes
`width` and `height` right after `y`, such as `width=3, height=2` for the
second training input, and the rules read the canvas's size from the solver's
`canvas_width` and `canvas_height`. Every implementation passes `kind=l9100`
for its block, so no instance takes the default. One class-level `if` case,
`if $Object.kind is l9100:`, selects the blocks of kind `l9100`, and the rules of
its body read the block's input state with `@first` anchors:
`($Object.orientation@first + 180) % 360` gives `orientation`,
`canvas_width - $Object.x@first - $Object.width` gives `x`, and
`canvas_height - $Object.y@first - $Object.height` gives `y`. The condition reads
the kind without an `@first` anchor, because no rule rewrites it. The three
rules share the one case because separate `if` rules with the same condition
text replace each other, as [Control Flow](../docs/README.md#8-control-flow)
in the language reference states, so a case per rule would keep only the
last. A block of any other kind,
the default `default` or an invented kind such as `l5555`, matches no case,
so the rules leave it unchanged. No rule reads another object, so the case
needs no exclusion of other kinds. The rules leave `width` and `height`
unchanged, because a half turn keeps the box's size while `orientation`
carries the turn, and create no other properties, so input and output states
share the same keys. Native output snapshots are captured with the pair's
implementation followed by `Object[:]`. The kind `l9100` is a single shape, as in
`dataset.28bf18c6.json` and `dataset.5582e5ca.json`, in both states.
Input masks retain each pair's
full-size 3 by 3 input canvas, with its zero cells padded `0`, and output masks
the complete 3 by 3 output; merging them reproduces each pair's input and
output. `output_value.x` and `output_value.y` record the turned block's
nonzero bounding-box origin.
`output_canvas` is `EXACT` because
each output keeps its input's canvas, including the empty top row of the
second training output. Orientation is each block's direction, and the half
turn adds 180 to it. The second training block is a corner of three colors,
whose full top row and left column meet at the top-left vertex of its box, so
it points 315 in its input state and 135 in its output state, where its bottom
row and right column meet at the bottom-right vertex. The first training block
and the test block are neither lines, corners, nor chevrons, so they are 0 in
their input states and 180 in their output states. The test pair follows the
training pairs at the same level and is annotated by the same rules.

`dataset.62c24649.json` annotates the three original training pairs from
`data\training\62c24649.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.62c24649.json`, four picture instances in
total, one per pair. Every input retains its original 3 by 3 canvas and every
output its original 6 by 6 canvas, cell for cell. Each input holds one picture
of the colors 1, 2, and 3 that reaches all four edges of its grid, with 7, 7,
and 5 cells in the training pairs and 6 in the test pair. Each output shows the
input grid four times: as it is in the top left, and in every other quarter as
the mirror image of its neighbors over the edge between them. Each training pair
settles this by itself: of the 4,096 ways to fill the four quarters with a turn
or a mirror image of the grid, only this one gives its output. Each object is
that whole picture, the figure seen first, and since it is mirrored as one, no
finer object is needed. The class, the masks, the snapshots, the kind `l9100`, a
single shape, and the output canvas, `EXACT`, are as in `dataset.46442a0e.json`.

The rules decide the kind from the place and the box, as the paragraphs on kinds
above describe. One `if $Object.kind is l9100:` turns the picture into the
figure that its four copies form. `$Object.mirror_directions is [right, down]`
names the sides on which mirror images join it, as in `dataset.8d5021e8.json`.
The original is the top-left copy, so `x` and `y` stay and only the size grows:
`width` is twice the distance from the picture's left edge to the grid's right
edge, as in `dataset.c9e6f938.json`, `height` is the same from its top edge
down, as in `dataset.8be77c9e.json`, and `volume` counts all four copies. Every
training picture reaches the grid's edges, so the pairs leave open whether the
mirror lines are those edges or the picture's own. The rules take the grid's,
which mirror a picture beside an empty column together with that column. The
`else` leaves an object of no kind without a cell; no pair holds one. The rules
create two properties, `kind` and `mirror_directions`. `orientation` is 0 in
both states, because no picture and no figure is a line, a corner, or a chevron.
The rules were fixed from the training pairs before the test pair was read, and
they annotate it unchanged. The code holds no quote.

The dataset has no validation rule, because its rules assume nothing that a
correctly measured object can break, and each object is mirrored on its own.
Offline, all 1,806 ways to divide the training pictures into objects gave the
right output. Of 104 wrong descriptions of the pictures, 45 still give it: all
24 with a wrong or missing orientation, which no rule reads, the 12 with too
small a width or height, the 6 that name a kind, and the 3 that describe the
picture twice. Another 30 draw nothing, among them all 18 with a wrong or
missing `x` or `y`. The other 29 state a wrong volume or none, which changes no
drawing, and `agentic` refuses the 26 wrong ones by measuring.

`dataset.6430c8c4.json` annotates the four original training pairs from
`data\training\6430c8c4.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.6430c8c4.json`, fifteen instances in total,
three per pair. Every input retains its original 9 by 4 canvas, 9 rows of 4
columns, and every output its original 4 by 4 canvas, with their colors,
positions, and zero cells. Each input shows two 4 by 4 panels, one above the
other, with a color-4 wall between them, the canvas's middle row. The upper
panel holds a color-7 figure and the lower one a color-2 figure. Each output is
one panel: it lays the lower panel over the upper one and paints color 3 every
cell that both figures leave empty, while every other cell is 0. The training
pairs settle this. Of 1,024 explanations, each panel turned or mirrored in any
of 8 ways, combined with each of the 16 ways to paint a cell by which of the two
figures cover it, only this one gives all four outputs, and no other gives more
than one. That is the relation of `dataset.1b2d62fb.json`, whose panels stand
side by side, and the world model is the same one turned on its side. What falls
short there falls short here: masks slid over each other and merged never show
the cells that neither figure covers, and the whole grid as one object only
lists the grid's empty cells once more. The objects are the upper figure, the
wall, and the lower figure, listed from top to bottom, each figure with all the
cells of its panel, whether or not they touch, and nothing finer is needed.

The class takes no `kind`. It takes `x`, `y`, `width`, `height`, `orientation`,
and `volume`, then `holes` as its only descriptive property: the `[column, row]`
places of the cells that a figure leaves empty in its panel, in reading order,
counted from the corner of the grid like `x` and `y`. The wall leaves no cell of
its row empty, so its list is empty. In the first training pair, the lower
figure is
`oeeb4b968ce74 is Object(x=0, y=6, width=4, height=3, orientation=0, volume=7, holes=[[0, 5], [1, 5], [2, 5], [3, 5], [0, 6], [2, 6], [3, 7], [1, 8], [2, 8]])`.
The rules decide the kind from the volume, the holes, and the height, in the
statement that the paragraphs on kinds above show. The transformation is one
`if $Object.kind is l9100:` with an `else`. Its first statement,
`$Object.holes is $Object.holes@first.map(hole => [hole[0], hole[1] % ((canvas_height + 1) / 2)])`,
slides the lower panel up over the upper one, by a panel and the wall. The
second introduces `points` as
`those hole in $Object.holes: all figure in Object if figure.kind is l9100: hole in figure.holes`,
the holes that every figure has. The case then introduces `fill_color` as 3 and
gives both figures the bounding box and the number of these points. The box
needs no callback: in `$Object.x is min of $Object.points[:, 0]`, the subscript
`[:, 0]` of [NUC 180](../docs/nuc-0180.md) takes the column of every point, and
`min of` from [NUC 75](../docs/nuc-0075.md) the least of them.
`dataset.99b1bc43.json` spells its box the same way. The five older datasets
with such a box use a callback, as in `$Object.points.min(point => point[0])` of
`dataset.1b2d62fb.json`, which gives the same states here. The `else` holds
`$Object.volume is 0`, so neither the wall nor an `unknown` object is drawn.

The rules create three properties, `kind`, `points`, and `fill_color`, leave
only `orientation` unchanged, and give the same states in every order of the
rules and of the objects, with the rules declared before or after them. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with all of the same pair's implementations together,
followed by `Object[:]`. Input masks retain each pair's full-size input canvas
and output masks the complete output, each padded with `0` outside its object.
Both figures share one output mask, the wall's is empty, and merging the masks
reproduces each pair's input and output. The shared spaces have 2, 5, 6, and 5
cells in the training pairs and 3 in the test pair. `output_canvas` is `FIT`,
because each output is one panel, smaller than the input canvas that `EXACT`
keeps. The shared space reaches all four edges of the panel only in the second
and third training pairs, so neither mode frames the other outputs, as in
`dataset.0520fde7.json`. Orientation is 90 for the wall, a horizontal line
without a head, and 0 for every figure, a pattern that is neither a line, a
corner, nor a chevron. The objects, the deciding properties, the rules, and the
canvas mode were fixed from the training pairs before the test pair was read,
and the same rules annotate it. The kinds are bare words and the class has no
default, so the message of the validation rule is the dataset's only quote.

The validation rule, that of `dataset.f2829549.json` with `l3058` for the wall,
follows the rule that decides the kind and requires every object to be the wall,
or a figure whose cells and holes fill a panel. An object that is neither would
drop out unnoticed and leave the holes of the other figure as the output. The
rule refuses nothing where no object fits the canvas, which spares the solver's
synthesized copies: they stand on 10 or 11 rows of 5 or 6 columns, so they stay
`unknown` and none is drawn. On the 11 rows of the first pair, the copies of
both figures fit by chance if their holes are listed for the five rows above or
below the middle one. Then the rule refuses the wall's copy, and one other pair
is all the solver needs. Offline, the rules were run on 2,000 random divisions
of the training grids into objects, 500 of each grid, with each object described
by its own cells. They refuse 959 and draw nothing for 1,041, and none gives a
wrong picture, against 959 without the validation rule. The rules were also run
on 1,978 descriptions of the twelve training objects with one thing wrong: a
number, the orientation, or the holes, two numbers swapped, one property left
out, a kind named, the canvas given as the box, or an object left out, described
twice, cut into its pieces, or joined with another. They refuse 459, of which
175 pass the solver's measuring, and 824 still give the right output. Another 18
draw nothing. The other 677 give a wrong picture, against 1,016 without the
validation rule: 8 leave out a figure, and 669 list as many holes as they should
but in wrong places, nearly all of them a covered cell in place of a hole or the
same hole twice. The rules hold only the number of holes against the measured
volume, so they cannot notice these. `agentic` notices all but 57 of the 677 on
the training pairs, with its training checks. In those 57 the shared space keeps
its box and its volume. The test input has no output to compare with, so there
it would miss any hole in a wrong place.

`dataset.662c240a.json` annotates the four original training pairs from
`data\training\662c240a.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.662c240a.json`, fifteen tile instances in
total, three per pair. Every input retains its original 9 by 3 canvas, 9 rows of
3 columns, and every output its original 3 by 3 canvas, with their colors and
positions; no grid has a zero cell. Each input is a stack of three 3 by 3 tiles,
and each tile is filled with two colors that no other tile of its grid has. Each
output is one of the tiles, unchanged: the odd one. The other two are symmetric,
which here means that they are their own mirror images over the main diagonal,
from the top left to the bottom right, and the odd tile is not. The training
pairs alone also fit a symmetry over either diagonal, or over any axis, because
the odd training tiles have none at all. But the main diagonal is the one axis
that all eight other training tiles share, and it tells every odd tile apart by
itself. The whole stack, the figure seen first, does not change as one: one tile
stays and two vanish. As a single object it would have to shrink to a tile that
none of its numbers names. The objects are therefore the three tiles that the
stack is made of, listed from top to bottom. Even whole tiles need one property
that the solver does not measure. All of them have a 3 by 3 box, nine cells, and
orientation 0. The odd tile has no place of its own, since it lies third,
second, third, and first in the training pairs, and the number of cells in each
color does not set it apart either. So each tile also lists its pattern, while
it stays one object. The class takes no `kind`. It takes `x`, `y`, `width`,
`height`, `orientation`, and `volume`, then `points` as its only descriptive
property: the `[column, row]` places of the cells in the tile's rarer color,
counted from the tile's top-left corner, in reading order. Nine cells cannot be
split evenly between two colors, so every tile has a rarer one, with two to four
cells here. The cells of the other color would serve as well, because a tile of
two colors is symmetric exactly when the cells of either color are. The class
takes no color, place in the stack, or canvas size, and no property says that a
tile is symmetric or odd, as in
`oe94e8498e4d2 is Object(x=0, y=0, width=3, height=3, orientation=0, volume=9, points=[[1, 0], [0, 1]])`
for the first tile of the first training pair. The rules decide the kind from
the box, the volume, and the points, in the one statement that the paragraphs on
kinds above show. `l3075`, a symmetric filled square, and `l1360`, one that is
not symmetric, are kinds of their own because no other dataset names a figure by
its symmetry. One case, `if $Object.kind is l1360:`, moves the odd tile to the
output's origin with `$Object.x is 0` and `$Object.y is 0`. Its `x` is 0 in
every pair already, because the stack is one tile wide; the case states both
because the tile becomes the whole output. The other case,
`if $Object.kind is not l1360:` with the body `$Object.volume is 0`, leaves
every other object no cell, so it is not drawn. It asks for `is not l1360`
instead of `is l3075` because an `unknown` object is not drawn either. The rules
create one property, `kind`, and give the same states in every order of the
rules and of the tiles, with the rules declared before or after them. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with all of the same pair's implementations together,
followed by `Object[:]`. Input masks retain each pair's full-size input canvas
and output masks the complete output, each padded with `0` outside its tile. The
output mask of a tile that is not drawn is empty, and merging the masks
reproduces each pair's input and output. `output_canvas` is `FIT` because each
output is one tile, smaller than the canvas that `EXACT` keeps, and a filled
tile reaches all four edges of the output. Orientation is 0 in both states,
because a tile is neither a line, a corner, nor a chevron, and no tile is
turned. The objects, the deciding properties, the rules, and the canvas mode
were fixed from the training pairs before the test pair was read, and the same
rules annotate it. The kinds are bare words and the class has no default, so the
message of the validation rule is the dataset's only quote.

The validation rule
`if Object.sum(tile => tile.volume@first) is canvas_width * canvas_height and not exactly 1 tile in Object: tile.kind is l1360:`
follows the rule that decides the kind and requires a complete stack to have
exactly one odd tile. Two would be drawn over each other at the output's origin,
and without one the output would be empty. The solver measures a tile's box and
volume but not its points, and one wrong point is enough to make a symmetric
tile odd. A stack that breaks the rule triggers
`throw 'Object {{$Object.id}} must belong to a stack in which exactly one tile differs from its diagonal mirror image'`.
The first condition asks whether the tiles fill the canvas. The rules run as
each tile is added, so it makes the rule wait for the last one. It also keeps
the rule from refusing the solver's synthesized copies, which do not fill their
larger canvas: a quarter turn carries the main diagonal over to the other one,
so a turned copy of a symmetric tile counts as odd as well, unless the tile is
its own mirror image over both. Offline, the rules refused all of 2,000 random
divisions of the training grids into objects, 500 of each grid, with each object
described by its own cells. With a kind rule that asked only for a square box,
295 of these drew a wrong picture, which is why the kind asks for a filled
square. The rules were also run on 1,094 descriptions of the twelve training
tiles with one thing wrong: a number, the orientation, or the points, `x` and
`y` swapped, one property left out, a kind named, the canvas given as the box, a
tile left out, described twice, cut into its two color regions, or joined with
another, or two tiles with each other's points. They refuse 294, and 730 give
the right output. Of the 402 with wrong points, 220 are refused, and in the
other 182 every tile keeps its kind, as it does when the points are the cells of
the other color, `[row, column]` places, or counted from 1. Without the rule, 71
of the 402 would draw a wrong tile. The rules draw nothing for 62, in which the
odd tile is missing or has a wrong volume or none, and a wrong tile for the last
8, in which the odd tile and another one have each other's points. `agentic`
notices all 70 on the training pairs, by measuring the tiles or with its
training checks. The test input has no output to compare with, so there it would
miss traded points.

`dataset.67385a82.json` annotates the four original training pairs from
`data\training\67385a82.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.67385a82.json`, nineteen figure instances in
total, 3, 4, 3, and 5 in the training pairs and 4 in the test pair. Every input
and output retains its original canvas, colors, positions, and zero cells: 3 by
3, 4 by 6, 4 by 4, and 5 by 6, rows by columns, in the training pairs and 5 by 5
in the test pair. Each input shows a few figures of color 3 on a background of
zero cells. Each output leaves the whole scene in place and repaints its larger
figures: every figure of three cells or more turns to color 8, and every lone
cell keeps color 3. The whole scene, seen first, does not change as one, because
part of it is repainted and the rest stays. The objects are therefore the
figures that the scene is made of, and since each of them keeps or changes its
color as a whole, no finer object is needed. The cells of a figure touch edge to
edge, and the figures are listed in reading order of their first cells: a corner
of three cells and two lone cells in the first training pair; a corner of four
cells and three lone cells in the second; a 2 by 2 block with a fifth cell below
it, a lone cell, and a corner of three cells in the third; a corner of three
cells, two lone cells, a 2 by 2 block, and a lone cell in the fourth; and a U of
five cells, two lone cells, and a 2 by 2 block in the test pair. Cells that
touch only at a corner belong to separate figures, which the first, second, and
fourth training pairs settle: in each of them a figure that is repainted touches
a lone cell at a corner, and the lone cell stays. The class takes no `kind`. It
takes `x`, `y`, `width`, `height`, `orientation`, and `volume`, then `color` as
its only descriptive property, with no cell list, output color, or canvas size,
as in
`o4e7b50714a26 is Object(x=1, y=0, width=3, height=2, orientation=225, volume=4, color=3)`
for the corner of the second training pair. `width` and `height`, the column and
row counts of the figure's box, are 1 and 1 for a lone cell and 2 or 3 for every
other figure, and `volume`, its number of cells, is 1 to 5. The rules decide the
kind from the volume and the box, in the one statement that the paragraphs on
kinds above show. `l3397`, the region that is repainted, and `l9389`, the region
that stays, are the kinds of `dataset.b1948b0a.json` and `dataset.d511f180.json`
too. They say what becomes of a figure, not what it looks like: the repainted
training figures have four different outlines. One case,
`if $Object.kind is l3397:` with the body `$Object.color is 8`, repaints a
figure. A figure that stays needs no case, because it keeps its color. No rule
reads `color`, but with it an output state says which color its figure has. Each
figure changes by its own count, whatever else its grid holds, so no population
operation appears. The rules create one property, `kind`, and leave `x`, `y`,
`width`, `height`, `orientation`, and `volume` unchanged, so an output state
differs from its input state in `kind` and, for a repainted figure, in `color`.
They give the same states in every order of the rules and of the figures, with
the rules declared before or after them. Native snapshots start with the pair's
`canvas_width` and `canvas_height`, and output snapshots are captured with all
of the same pair's implementations together, followed by `Object[:]`. Input
masks retain each pair's full-size input canvas and output masks the complete
output, each padded with `0` outside its figure; merging them reproduces each
pair's input and output. `output_canvas` is `EXACT` because each output keeps
its input's canvas, including the empty first column of the second training
pair, which `FIT` would crop. Orientation is the same in both states because no
figure turns: 45 for the corners of the first and fourth training pairs, 225 for
the one of the second, and 135 for the one of the third, which point toward
their vertices, and 0 for every other figure. The kinds are bare words and the
class has no default, so the message of the validation rule is the dataset's
only quote.

The training pairs leave open where the line between the two sorts lies. Their
repainted figures have 3, 4, 5, 3, 3, and 4 cells, and the nine figures that
stay have one cell each, so the pairs also fit repainting every figure of more
than one cell. The rules claim only a change that the pairs show. They name the
smallest count that is repainted in any training pair, as the rule of
`dataset.aedd82e4.json` names the only count that changes in its pairs, so a
figure of two cells would keep its color. The training pairs also fit repainting
every figure that is larger than the smallest one of its grid, because every
training input holds a lone cell, and repainting only figures at least two cells
wide and two cells high, because no training figure is a straight line. The
rules read each figure's own count alone, because no two training figures with
the same count fare differently. The objects, the deciding properties, the
rules, and the canvas mode were fixed from the training pairs before the test
pair was read, and the same rules annotate it. The test pair does not settle
these questions either: it has lone cells too, and no figure of two cells and no
straight line.

The validation rule
`if $Object.kind is not l3397 and $Object.kind is not l9389:` follows the rule
that decides the kind and refuses an object of neither kind. It triggers
`throw 'Object {{$Object.id}} must be one piece whose cells touch edge to edge'`.
By their number alone, the three lone cells of the second training pair,
described as one object, would be repainted. An object whose cells cannot hold
together may mix cells that are repainted with cells that stay, so neither color
would fit all of it, and leaving it undrawn would lose cells that every output
keeps. The rule names both kinds instead of asking for `is unknown` because an
object whose implementation leaves out the volume, the width, or the height has
the kind `null`. The condition treats width and height alike, so it also holds
for the solver's synthesized copies, which are turned a quarter turn. Offline,
the rules were run on all 929 ways to divide the cells of the first two training
grids into objects, with each object described by its own cells. They give the
right output for 2, refuse 915, and give a wrong picture for 12, against 922
without the validation rule. Of 1,000 random divisions of the other two grids,
they refuse 984 and give a wrong picture for 15, against 997 without the rule.
The rules were also run on 995 descriptions of the fifteen training figures with
something wrong: a number, the orientation, or the color, two numbers swapped,
one property left out, a kind named, the canvas given as the box, or a figure
left out, described twice, joined with others, or cut into parts. They refuse
212, and 244 still give the right output, among them all 105 with a wrong
orientation, which no rule reads. The other 539 do not. `agentic` notices 456 of
these on the training pairs, by measuring the figures or with its training
checks. Of the other 83, 30 leave out a place, which it refuses on the test
input, 9 leave out the color of a lone cell, 35 cut a figure into parts, and 9
join figures that have enough cells for their common box. A rule against cuts
would have to tell whether two objects touch, and their numbers do not always
say so: in the first training pair the box of a lone cell lies right below the
box of the three-cell figure, although no edge of the cell touches that figure.

`dataset.67a3c6ac.json` annotates the three original training pairs from
`data\training\67a3c6ac.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.67a3c6ac.json`, four pattern instances in
total, one per pair. Every input and output retains its original canvas, colors,
and positions, 4 by 4, 7 by 7, and 6 by 6 in the training pairs and 3 by 3 in
the test pair, and no grid has a zero cell. Each input is one pattern in the
colors 1, 2, 6, and 7 that fills its canvas, and each output is its left-right
mirror image: the first column becomes the last, the second the last but one.
Each training pair settles this alone, against every other order of its rows or
its columns and every other turn or mirror of its grid. Each object is that
whole pattern, and since it is mirrored as one, no finer object is needed.

The class, the masks, the snapshots, the kind `l9100`, the output canvas,
`EXACT`, and the rules are those of `dataset.68b16354.json`, with columns in the
place of rows. So the `mirror_axis` is upright here: it runs from the first row
to the last at column `(canvas_width - 1) / 2`. An odd number of columns has a
middle one, which holds the axis and stays, 3 for seven and 1 for three. With an
even number, the axis runs between the two middle ones, at 1.5 for four and 2.5
for six, and every column moves. The number of rows only sets where it ends. Its
column alone would say as much, but in this form one reflection over the line
from `start` to `end` draws the outputs of all three datasets with a
`mirror_axis`, `dataset.74dd1130.json` among them.

As there, the axis is the middle of the grid, not of the object's own box, which
the pairs leave open. Offline, the rules gave the right output for all 545
divisions of the training patterns into 2 to 49 objects that were tried, and
with each object's own axis for 112.
`$Object.x is canvas_width - $Object.x@first - $Object.width` moves such a part
to its mirrored columns. In the solver's practice copies, whose first row and
column are empty, it moves the pattern one column to the left. The rules create
only `kind` and `mirror_axis`, orientation is 0 in both states, and the code
holds no quote. They give the same states in any order. They were fixed from the
training pairs before the test pair was read, and they annotate it unchanged.

The dataset has no validation rule, because its rules assume nothing that a
correctly measured object can break. Of 329 wrong descriptions of the patterns,
138 still give the right output as the solver scores it, by the colored cells
alone, 135 leave out cells and give a wrong one, and 56 draw nothing or state no
row. `agentic` notices 281 of the 329 by measuring. Of the other 48, only 6 give
no output, those without the column or the width.

`dataset.67a423a3.json` annotates the three original training pairs from
`data\training\67a423a3.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.67a423a3.json`, four cross instances in total,
one per pair. Every input and output retains its original canvas of 4 by 4, 8 by
8, 6 by 6, and 12 by 12, cell for cell. Each input shows a full row in one color
and a full column in another. In the output, the eight cells around the one they
share have color 4, those of the lines and the empty ones alike, and every other
cell stays, the shared one among them.

What the training pairs settle is this ring. Of 279,279 readings that were
tried, 7 give all three outputs, and all of them recolor the same eight cells
with color 4. They differ only in how they find the shared cell, which lies on
the main diagonal of every training grid. The rules take it as the picture shows
it, where the full row and the full column cross.

The figure seen first is the cross, so each object is one whole cross. Nothing
finer is needed: the ring takes cells of both lines and of the ground between
them. As two objects, both lines would have to draw it, and in the solver's
practice copies, which turn each object by itself, they would no longer cross.
The class adds `crossing` to the standard properties, the column and the row of
the shared cell, as `dataset.bdad9b1f.json` names the place where its lines
meet. The masks and snapshots are as in `dataset.46442a0e.json`, and
`output_canvas` is `EXACT`. The first object is
`od3760ee8218f is Object(x=0, y=0, width=4, height=4, orientation=0, volume=7, crossing=[1, 1])`.
One `if $Object.kind is l1707:` lays the ring:

```nuc
$Object.rim is (those row in 0..<canvas_height, column in 0..<canvas_width: max of [Math.abs(column - $Object.crossing[0]), Math.abs(row - $Object.crossing[1])] is 1).map(cell => [cell.column, cell.row])
$Object.rim_color is 4
$Object.volume is $Object.volume@first + (count cell in $Object.rim: cell[0] is not $Object.crossing[0] and cell[1] is not $Object.crossing[1])
```

`rim` lists the cells of the grid one step away from the crossing, as a column
and a row each, and `rim_color` is their color, as in `dataset.dc1df850.json`.
`volume` gains those that were empty, which lie in neither the column nor the
row of the crossing; it reads `rim` and has to follow it. Every cell outside
`rim` keeps its color. The rules create `kind`, `rim`, and `rim_color`, and the
three declarations give the same states in every order. They were fixed from the
training pairs before the test pair was read, and they annotate it unchanged.

The validation rule refuses an object that is not a row and a column with its
`crossing` inside its box, because the rules lay the ring around that place. Its
message is the dataset's only quote. Offline, it refused 547 of 550 divisions of
the training grids into objects, and the other three, the whole crosses, gave
the right output. Of 411 descriptions with one thing wrong the rules refused
234, and 72 still gave the right output. `agentic` notices 61 of the other 105
on any input, and 18 more on a training input, whose output it can compare, but
not the 26 with a wrong `crossing` that leaves an arm on every side, since it
cannot measure that place. The solver's practice copies of all three training
pairs validate. No pair has a crossing at the edge of the grid, where the rules
cut the ring off.

`dataset.67e8384a.json` annotates the four original training pairs from
`data\training\67e8384a.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.67e8384a.json`, five picture instances in
total, one per pair. Every input retains its original 3 by 3 canvas and every
output its original 6 by 6 canvas, cell for cell. Each input holds one picture
of three or four colors that fills its grid with 9 cells. Each output shows the
input grid four times, as in `dataset.62c24649.json`: as it is in the top left,
and in every other quarter as the mirror image of its neighbors over the edge
between them. Each training pair settles this by itself, against the 4,095 other
ways to turn or mirror the four copies. Each object is that whole picture, and
since it is mirrored as one, no finer object is needed.

The class, the masks, the snapshots, the kind `l9100`, the rules, and the output
canvas, `EXACT`, are as there. The rules create `kind` and `mirror_directions`.
The figure is 6 by 6 with 36 cells, and `x`, `y`, and `orientation` are 0 in
both states. Because every training picture fills its grid, the pairs also fit
narrower rules. Offline, the rules as they are gave the right output for all
84,588 ways to divide the training pictures into objects. A kind rule that asks
for a filled box does so for 1,288 of them, and one that asks for a filled grid
only for the 4 undivided pictures. Mirror lines on an object's own edges instead
of the grid's do so for 1,228. The rules were fixed from the training pairs
before the test pair was read, and they annotate it unchanged. The code holds no
quote.

The dataset has no validation rule, because its rules assume nothing that a
correctly measured object can break. Of 148 wrong descriptions of the pictures,
60 still give the right output: all 32 with a wrong or missing orientation,
which no rule reads, the 16 with too small a width or height, the 8 that name a
kind, and the 4 that describe the picture twice. Another 40 draw nothing, among
them all 24 with a wrong or missing `x` or `y`. The other 48 state a wrong
volume or none, which changes no drawing, and `agentic` refuses the 44 wrong
ones by measuring.

`dataset.68b16354.json` annotates the three original training pairs from
`data\training\68b16354.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.68b16354.json`, four pattern instances in
total, one per pair. Every input and output retains its original canvas, colors,
and positions, 5 by 5 in the first two pairs and 7 by 7 in the other two, and no
grid has a zero cell. Each input is one pattern in the colors 1, 2, 3, 4, 7, and
8 that fills its canvas, and each output is its top-bottom mirror image: the
first row becomes the last, the second the last but one, and the middle row
stays. Each training pair settles this alone, against every other order of its
rows or its columns and every other turn or mirror of its grid. Each object is
that whole pattern, and since it is mirrored as one, no finer object is needed.

The class, the masks, the snapshots, the kind `l9100`, and the output canvas,
`EXACT`, are those of `dataset.a416b8f3.json`. The rules state the change with
the `mirror_axis` of `dataset.74dd1130.json`, in the same form: the line over
which a whole object is mirrored in place, here from the first column to the
last at row `(canvas_height - 1) / 2`. That is the middle row, 2 for five rows
and 3 for seven, so the line is level and can only swap top and bottom. On an
even number of rows, which no pair shows, it runs between the two middle ones,
at 1.5 for four, and every row moves. The number of columns only sets where it
ends. A `mirror_direction`, as in `dataset.f25ffba3.json`, would name the side
on which a mirror image joins its figure, but nothing is added here.

The axis is the middle of the grid, not of the object's own box, although the
two are one line in these pairs. Offline, the rules gave the right output for
all 548 divisions of the training patterns into 2 to 49 objects that were tried,
and with each object's own axis for 114.
`$Object.y is canvas_height - $Object.y@first - $Object.height` moves such a
part to its mirrored rows. The solver's practice copies leave the first row and
column of a larger grid empty, and the rules mirror that grid, so the pattern
moves up by one row. The rules create only `kind` and `mirror_axis`, orientation
is 0 in both states, and the code holds no quote. They give the same states in
any order. They were fixed from the training pairs before the test pair was
read, and they annotate it unchanged.

The dataset has no validation rule, because its rules assume nothing that a
correctly measured object can break. Of 327 wrong descriptions of the patterns,
138 still give the right output as the solver scores it, by the colored cells
alone, 133 leave out cells and give a wrong one, and 56 draw nothing or state no
column. `agentic` notices 279 of the 327 by measuring. Of the other 48, only 6
give no output, those without the row or the height.

`dataset.6d0aefbc.json` annotates the four original training pairs from
`data\training\6d0aefbc.json`, in order, followed by its test pair, five
block instances in total, one per pair. Every input retains its original
3 by 3 canvas and every output its original 3 by 6 canvas, 3 rows of 6
columns, with their colors and positions. No cell is
zero: each grid is one block of colors 1, 6, and 8, only 1 and 6 in the fourth
training pair, so each object is that whole block, the figure seen first, and
its box is the whole canvas. Each output sets the block beside its
left-right mirror image: the input reappears unchanged in the left three
columns, and its column c reappears as column 5 - c, so every output row reads
the same from right to left as from left to right. Repeating the block to the
right without mirroring it reproduces no training output, because no training
block is left-right symmetric, and neither does setting its half turn or its
top-bottom mirror image to the right, or its mirror image on its left. Every
block fills its canvas, so its own right edge is the canvas's right
edge: the canvas-edge rule of `dataset.c9e6f938.json`,
`$Object.width is 2 * (canvas_width - $Object.x@first)`, and doubling the block's
own width give the same 6 columns in every training pair, and the rules take
the latter, which reads only the block. These choices were fixed from the
training pairs before the test pair was read; the test block happens to be
left-right symmetric, and the same rules annotate it. The class takes the
optional `kind` first, then `x`, `y`, `width`, `height`, `orientation`, and
`volume`. `width` and `height` are the column and row counts of the
block's box, the nonzero bounding box of its input mask, and `volume` the
number of its nonzero cells, 3, 3, and 9 in every pair, with no
color, parts list, or canvas size, because the rules need none: the block's
cells travel in its masks. Its class declaration is that of
`dataset.6150a2bd.json`. No instance takes the default: each implementation
passes `kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9`.
One class-level `if` case,
`if $Object.kind is l9100:`, selects the blocks of kind `l9100`, and the two
rules of its body turn each such block into the figure
it forms with its mirror image:
`$Object.width is $Object.width@first * 2` makes the figure twice as wide as the
block, 6 columns, as `dataset.28bf18c6.json` multiplies its shape's width by
its copies, and `$Object.volume is $Object.volume@first * 2` counts the block's
cells with their mirror images. The condition reads the live kind, which never
changes, because no rule assigns `kind`, so each block keeps its input kind in
its output. The two rules
share the one case because
separate `if` rules with the same condition text replace each other, as
[Control Flow](../docs/README.md#8-control-flow) in the language reference
states, so a case per rule would keep only the last. A block of any other
kind, the default `default` or an invented kind such as `l5555`, matches no
case, so the rules leave it unchanged: its output state equals its input state.
The rules leave `x`, `y`, `height`, and `orientation`
unchanged, because the figure keeps the block's top-left corner and rows, and
state no `mirror_axis`, because the box grows only in `width`, to the right. Each grid holds a single block and
shows no relation between objects, so no population operation appears, and
the case needs no exclusion of other kinds. The rules create no property, so
input and output states share the same keys and differ only in `width` and
`volume`, and the rules give the same states with the case's rules in reverse
order and with the case declared after the instance.
Native snapshots start with the
pair's `canvas_width` and `canvas_height`, and output snapshots are captured
with the pair's implementation followed by `Object[:]`. Kinds identify the
geometry: `l9100` is a single shape, as in `dataset.6150a2bd.json`, which each
block keeps when it grows into its figure, as in `dataset.c9e6f938.json`. Input
masks retain each pair's full 3 by 3 input canvas and output masks the complete
3 by 6 output; with one block per grid, each mask equals its pair's grid, and
merging them reproduces each pair's input and output. Each output
state's `x`, `y`, `width`, and `height`, 0, 0, 6, and 3, are the figure's
nonzero bounding box in its output mask. `output_canvas` is `EXACT`: the
composed canvas starts at the input's 3 by 3 dimensions and grows right to
retain the figure placed from column 0, giving the 3 by 6 outputs, as
`dataset.c9e6f938.json` grows its canvas right.
`FIT` would compose the same outputs, because
each output's nonzero cells span its canvas, but the outputs keep the input's
origin and cut nothing from a larger canvas. Orientation is 0 in both states:
each block, every cell of its box colored, is neither a line, a corner, nor a
chevron, and its mirror image is part of the figure, not a turn.
The test pair follows the training pairs at the same level and is annotated by
the same rules.

The declarations open with the validation rule
`if $Object.x + $Object.width@first is not canvas_width:`, which holds every
block to the right edge of its canvas: the rule below doubles its width, and
the mirrored copy lies against the input's right edge only when the block
reaches it. The check reads the original width with `@first`. A block that
misses the edge triggers
`throw 'Object {{$Object.id}} must reach the right edge of the canvas'`.

`dataset.6e02f1e3.json` annotates the five original training pairs from
`data\training\6e02f1e3.json`, in order, followed by its test pair, six mosaic
instances in total, one per pair. Every input and output retains its original
3 by 3 canvas, colors, positions, and zero cells; no input has a zero cell.
Each input is one mosaic of 9 cells that fills its canvas, in one,
two, or three colors: 2 and 3; 3, 4, and 2; 4; 3; and 4 and 3 in the training
pairs, and 4, 2, and 3 in the test pair. Each object is that whole mosaic, the
figure seen first, whose 3 by 3 box spans the canvas from its origin, 0 and 0.
Each output replaces the mosaic with one straight line of three
color-5 cells across the canvas, on a background of zero cells, and the number
of colors in the mosaic decides the line: one color gives the top row, two
colors the main diagonal, from the top-left corner to the bottom-right, and
three colors the other diagonal, from the top-right corner to the bottom-left.
The third and
fourth training mosaics have one color, the first and fifth two, and the
second three, as does the test mosaic. Neither the colors nor the top row
decides the line: color 3 appears in the first, second, fourth, and fifth
training mosaics, which give all three lines, and every training mosaic's top
row is a single color. The whole mosaic changes as one: all its cells give way
to one line that follows none of its color regions, so each grid holds one
object, as in `dataset.3c9b0459.json` and `dataset.74dd1130.json`, rather
than the color regions of `dataset.9565186b.json`. The training pairs alone
also fit counting edge-connected pieces, because every training color forms
one piece; the rules count colors instead, a choice fixed from the training
pairs before the test pair was read, and in the test mosaic colors 2 and 3
each split into three single cells. Every canvas is 3 by 3, so the training
pairs alone also fit a line of three cells on a canvas of any size; the line
instead crosses the whole canvas, from edge to edge or corner to corner, and
its orientation names its axis, so the rules state no length: every line keeps
the mosaic's `width`, which spans the canvas. The class takes the optional
`kind` first, then the standard entries `x`, `y`, `width`, `height`,
`orientation`, and `volume`, in that order, where `width` and `height` are the
column and row counts of the mosaic's
box, the nonzero bounding box of its input mask, and `volume` the number of its
nonzero cells, 3, 3, and 9 in every pair, and then `parts`, a flat list
of the mosaic's nonzero cell colors in reading
order, as in `dataset.5582e5ca.json`, such as `[2, 2, 2, 3, 2, 3, 3, 3, 3]`
for the first training input, as its only descriptive property, with no color
list, color count, line direction, or canvas size, so no input property names
the count or the line. Each implementation passes `kind=l9100` first
and `width=3, height=3` right after `y`, as in
`of30b9a69fe75 is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9, parts=[2, 2, 2, 3, 2, 3, 3, 3, 3])`
for the first training input. Two `if` cases turn a mosaic of kind `l9100`,
and no other object, into the line: the first, `if $Object.kind is l9100:`, holds
three rules, and the second,
`if $Object.kind is l9100 and $Object.orientation is 90:`, holds one. The
three rules share one case because separate `if` cases with the same condition
text replace each other. Both conditions read the live kind, which never
changes, because no rule assigns `kind`, so each mosaic keeps its input kind in
its output, and the second holds once the lookup has turned the orientation to
90. In the first case,
`$Object.fill_color is 5` introduces `fill_color`, which is absent before the
rules run, because the line is gray whatever the mosaic's colors.
`$Object.volume is max of [$Object.width, $Object.height]` counts the line's cells, one
for each step along the longer side of its box: 3 for the top row and for
either diagonal.
`orientation` is `{1: 90, 2: 135, 3: 45}[$Object.parts.distinct().length]`: the
list query `distinct` of [NUC 71](../docs/nuc-0071.md) keeps each of the
mosaic's colors once, so its length is the number of colors, and the object
literal, keyed by that number, states each count's axis once, by the shared
convention for straight lines without a head, where vertical is 0 and
horizontal is 90, so the main diagonal, which runs from northwest to southeast,
is 135 and the other diagonal 45. No
arithmetic relates the counts to the axes, so the rule looks the axis up, and
it reads no orientation, so it rewrites `orientation` without an `@first`
anchor. The
second case's `$Object.orientation is 90` uses `is`, the spelling of `==` that
[NUC 86](../docs/nuc-0086.md) adds, and the case sets `height` to 1, guarding
on a horizontal line: the line along the top row is
one row tall, the one change in the shape's size, while a diagonal crosses the
mosaic's whole 3 by 3 box and keeps its input `height`. The rule reads the
orientation that the lookup gives and writes `height` only for the horizontal
line, so it reads the orientation without an `@first` anchor, and no rule
writes `width`. Each
training grid holds a single mosaic and shows no relation between objects, so
no population operation appears; the count is a list query over the mosaic's
own cells. The rules leave `x` and `y` unchanged, because every line's box
starts at the canvas's origin, 0 and 0, where the mosaic's box starts, also
for the other diagonal, whose cells run from the top-right corner. They create
no other property, so each output state adds only `fill_color` to its
input state's keys, keeps its input kind, its orientation turns 90, 135, or
45, and its `height` turns 1 for the top-row line, so its `width` and `height`
are the line's bounding box: 3 and 1 for the top row and 3 and 3 for a
diagonal, and its `volume` turns 3.
A mosaic with the default `default` or an invented kind such as `l5555` matches
neither case, so no rule touches it: its output state equals its input state,
and the rules raise no error and need no rule for other kinds.
Native snapshots start with the pair's `canvas_width` and `canvas_height`, and
output snapshots are captured with the pair's implementation followed by
`Object[:]`. Kinds identify the geometry: `l9100` is a single shape, as in
`dataset.28bf18c6.json` and `dataset.3c9b0459.json`, which each mosaic keeps as
its line's kind.
Input masks retain each pair's full-size 3 by 3 input canvas and output masks
the complete 3 by 3 output, padded with `0` outside the object; with one
object per grid, each mask equals its pair's grid, and merging them reproduces
each pair's input and output. Each output mask's nonzero bounding box and
number of nonzero cells equal its output state's `x`, `y`, `width`, `height`,
and `volume`: the line's box from 0 and 0 with its 3 cells.
`output_canvas` is `EXACT` because each output keeps its input's 3 by 3
canvas, including the two empty rows below the top-row line that `FIT` would
crop from the third and fourth training outputs. Orientation is 0 in every
input state, where the mosaic is not turned, and the line's axis, 90, 135, or
45, in every output state. The test pair follows the training pairs at the same
level and is annotated by the same rules.

The validation rule `if $Object.parts.length is not $Object.volume@first:`
requires one part per input cell: the line's orientation follows the number
of colors in `parts`, a list that the solver cannot measure as it measures
`volume`. The check reads the input volume, not that of the shorter output
line. A mosaic with a part too few or too many triggers
`throw 'Object {{$Object.id}} must have one part per input cell'`.

`dataset.6f8cd79b.json` annotates the four original training pairs from
`data\training\6f8cd79b.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.6f8cd79b.json`, five instances in total, one
per pair. Every input and output retains its original canvas and zero cells:
3 by 3, 4 by 3, 5 by 4, and 5 by 6, rows by columns, in the training pairs and
7 by 6 in the test pair. No input has a nonzero cell. Every output shows a frame
of color 8, one cell thick, along the four edges of the same canvas, and its
inside stays 0. That is how the grid reads as a whole, and the rules say just
that. An empty input leaves nothing to divide into objects, so each pair holds
one object, which has no cell in the input and is the whole frame in the output.
No finer object is needed, and four objects, one for each edge, would have to be
told apart by a property that nothing in an empty input shows. The object's
input mask has no nonzero bounding box, so its implementation states 0 for the
place, the box, and the volume, the same in every pair, as in
`o8e3b7577533d is Object(x=0, y=0, width=0, height=0, orientation=0, volume=0)`
for the first. The class takes no `kind`, color, or canvas size: `x`, `y`,
`width`, `height`, `orientation`, and `volume` are all its properties. The rules
decide the kind from the volume, in the one statement that the paragraphs on
kinds above show: `l4768`, an object without a cell, is a kind of its own
because no other dataset has such an object. One case,
`if $Object.kind is l4768:`, turns it into the frame. It sets `x` and `y` to 0
and `width` and `height` to the solver's `canvas_width` and `canvas_height`, so
the frame's box is the canvas. It introduces `rim_color` as 8, the color of the
cells along the edges of that box, under the name that `dataset.curve.json`
gives the color of the cells around its point, and
`$Object.volume is $Object.width * $Object.height - max of [$Object.width - 2, 0] * max of [$Object.height - 2, 0]`
counts them: the cells of the box without those of its inside. The shorter
`2 * ($Object.width + $Object.height) - 4` gives the same number for every pair,
but 8 instead of 5 for a canvas of one row and five columns, where every cell
lies on an edge. The statements of a block run in order, so the count follows
the two sizes. A last case, `if $Object.kind is not l4768:` with the body
`$Object.volume is 0`, leaves any other object no cell, so it is not drawn. It
does not ask for `is unknown` because an implementation that leaves out the
volume gives the kind `null`. No pair holds such an object. The frame follows
from the canvas alone, so no population operation appears. The rules create two
properties, `kind` and `rim_color`, and leave `orientation` unchanged. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with the pair's implementation followed by `Object[:]`.
Input masks keep each pair's full-size input canvas and hold only `0`, and
output masks hold the complete output; merging them reproduces each pair's input
and output. `output_canvas` is `EXACT` because each output keeps its input's
canvas; the frame reaches all four edges, so `FIT` would frame the same grids.
Orientation is 0 in both states, because a frame is neither a line, a corner,
nor a chevron. The object, the deciding property, the rules, and the canvas mode
were fixed from the training pairs before the test pair was read, and the same
rules annotate it. The kinds are bare words, and with neither a class default
nor an error message the code holds no quote.

The dataset has no validation rule, because its rules assume nothing that an
object without a cell can break: they draw the right frame on a canvas of any
size, down to a single cell, and an object described twice draws the same frame
twice. Offline, the rules were run on 218 descriptions of the four training
objects with something wrong: a number or the orientation, one property left
out, a kind named, the canvas given as the box, the object left out or described
twice, or the grid described as other objects, such as its blank cells or its
four edges. None gives a wrong picture. Of the 218, 134 still give the right
output, because the rules read only the volume, and 84 draw nothing: every one
with another volume or none, and the four that leave out the object.

`agentic` cannot follow this description yet. Its workbench refuses every
instance without a cell as `empty_instance`, on a training input and on the test
input, any cell that an instance claims on an empty grid as `cell_mismatch`, and
an object that a rule creates as `unknown_object`. That leaves only empty lists
of instances, with which nothing is drawn and the prediction is the empty grid.

`dataset.6fa7a44f.json` annotates the four original training pairs from
`data\training\6fa7a44f.json`, in order, followed by its test pair, five
block instances in total, one per pair. Every input retains its original
3 by 3 canvas and every output its original 6 by 3 canvas, 6 rows of 3
columns, with their colors and positions. No cell is zero: each grid is one
block of three or four colors, 9, 1, 4, and 2; 4, 8, 7,
and 6; 7, 9, 5, and 1; and 2, 6, and 9 in the training pairs, in reading
order, and 2, 9, 8, and 5
in the test pair, so each object is that whole block, the figure seen first,
and its box is the whole canvas. Each output stacks the block over
its top-bottom mirror image: the input reappears unchanged in the top three
rows, and its row r reappears as row 5 - r, so the output reads the same from
the bottom up as from the top down. Repeating the block below without
mirroring it reproduces no training output, because no training block is
top-bottom
symmetric, and neither does setting its left-right mirror image below it or
its top-bottom mirror image above it; a half turn of the block placed below
reproduces only the second training pair, whose rows each read the same from
right to left. Every block fills its canvas, so its own bottom edge is the
canvas's bottom edge: the canvas-edge rule of `dataset.8be77c9e.json`,
`$Object.height is 2 * (canvas_height - $Object.y@first)`, and doubling the block's
own height give the same 6 rows in every training pair, and the rules take
the latter, which reads only the block, as `dataset.6d0aefbc.json` doubles
its block's width. These choices were fixed from the training pairs before
the test pair was read; the test block is neither top-bottom nor left-right
symmetric, and the same rules annotate it. The puzzle is the top-bottom
counterpart of `dataset.6d0aefbc.json`, which sets its block beside its
left-right mirror image. The class takes the optional `kind` first, then only
the standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`,
in that order, where `width`
and `height` are the column and row counts of the block's box, the nonzero
bounding box of its input mask, and `volume` the number of its nonzero cells,
3, 3, and 9 in every pair, with no color,
parts list, or canvas size, because the rules need none: the block's cells
travel in its masks. Its class declaration is that of `dataset.6d0aefbc.json`.
No instance takes the default: each implementation passes
`kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9`. One `if`
case, `if $Object.kind is l9100:`, turns every block of kind `l9100`, and
no other object, into the figure it forms with its mirror image, with two
rules that share the case because separate `if` cases with the same condition
text replace each other. The condition reads the live kind, which never
changes, because no rule assigns `kind`, so each block keeps its input kind in
its output.
`$Object.height is $Object.height@first * 2` makes the figure twice as tall as the
block, 6 rows, anchored with `@first` because the rule rewrites `height`
itself, and `$Object.volume is $Object.volume@first * 2` counts the block's cells
with their mirror images, anchored the same way. The rules leave `x`, `y`,
`width`, and `orientation` unchanged, because the figure keeps the block's
top-left corner and columns, and state no `mirror_axis`, the property of
`dataset.74dd1130.json`, because the box grows only in `height`, down. Each grid holds a single block
and shows no relation between objects, so no population operation appears.
The rules create no property, so input and output states share the same keys
and differ only in `height` and `volume`; the
case gives the same states with its rules in reverse order and when declared
after the instance. A figure with the default `default` or an invented kind
such as `l5555` does not match the case, so no rule touches it: its output
state equals its input state, and the rules raise no error and need no rule
for other kinds. Native snapshots
start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with the pair's
implementation followed by `Object[:]`. Kinds identify the geometry: `l9100` is
a single shape, as in `dataset.6d0aefbc.json` and `dataset.3c9b0459.json`,
which each block keeps when it grows into its figure, as in
`dataset.8be77c9e.json`. Input masks retain each pair's full 3 by 3 input
canvas and output masks the complete 6 by 3 output; with one object per
grid, each mask equals its pair's grid, and merging them reproduces each
pair's input and output. Each
output state's `x`, `y`, `width`, and `height`, 0, 0, 3, and 6, are the
figure's nonzero bounding box in its output mask. `output_canvas` is `EXACT`:
the composed canvas starts at the input's 3 by 3 dimensions and grows down to
retain the figure placed from row 0, giving the 6 by 3 outputs, as
`dataset.8be77c9e.json` grows its canvas down; every block starts on the top
row, so the composed canvas reaches all 6 rows. `FIT` would compose the same
outputs, because no output cell is zero, but the outputs keep
the input's origin and cut nothing from a larger canvas. Orientation is 0 in
both states: each block, every cell of its box colored, is neither a line, a
corner, nor a chevron, and its mirror image is part of the figure, not a
turn. The test pair follows the training pairs at the same level and is
annotated by the same rules.

The declarations open with the validation rule
`if $Object.y + $Object.height@first is not canvas_height:`, which holds every
block to the bottom edge of its canvas: the rule below doubles its height, and
the mirrored copy lies against the input's bottom edge only when the block
reaches it. The check reads the original height with `@first`. A block that
misses the edge triggers
`throw 'Object {{$Object.id}} must reach the bottom edge of the canvas'`.

`dataset.7447852a.json` annotates the three original training pairs from
`data\training\7447852a.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.7447852a.json`, four line instances in total,
one per pair. Every input and output retains its original canvas of 3 rows and
10, 15, 18, and 25 columns, cell for cell. Each input shows one zigzag line of
color 2 that starts in the upper left corner and runs down and up to the right
edge. In the output the line stays, and every third pocket of empty cells
between it and the lower or upper edge is filled with color 4, counted from the
left and starting with the first one.

The training pairs settle this. Of 2,200 ways to fill pockets at even steps,
counted from either side, among all of them or only some, whole or in part, no
other gives all three outputs. One thing stays open: every line starts in the
upper left corner, and no property tells a line that does not. For one from the
lower left corner the rules would list cells of the line itself.

Each object is the whole line, the only figure of the input, so nothing finer is
needed. A pocket has no cell in the input that the solver could measure, so the
rules find the pockets from the turns of the line. Turn number `n`, counted from
0 at the line's start, lies in column `n * (canvas_height - 1)`, in the top row
for an even `n` and in the bottom row for an odd one, and its pocket holds the
cells that are farther from it in rows than in columns. The class, the masks,
the snapshots, the `else`, and the output canvas, `EXACT`, are as in
`dataset.46442a0e.json`. One `if $Object.kind is l9100:` lists the cells to
fill:

```nuc
$Object.filled_cells is those row in 0..<canvas_height, column in 0..<canvas_width: any pocket in (0..<canvas_width)[::3]: Math.abs(column - pocket * (canvas_height - 1)) < Math.abs(row - pocket % 2 * (canvas_height - 1))
$Object.new_color is 4
$Object.volume is $Object.volume@first + $Object.filled_cells.length
```

The slice takes every third pocket, as that of `dataset.ba26e723.json` takes
every third column. A pocket that an edge cuts off is found like a whole one,
even where its turn would lie past the right edge. The rules name no size of a
grid: for all 212 lines of up to 8 rows and 30 columns that were tried, they
list the same cells as a search that takes every third empty region. `new_color`
is the color of the listed cells alone, as in `dataset.d406998b.json`, so the
line keeps its own. The box stays the same, and `orientation` stays 0, because a
zigzag points nowhere. The rules create `kind`, `filled_cells`, and `new_color`.
They were fixed from the training pairs before the test pair was read, and they
annotate it unchanged.

The dataset has no validation rule, because the kind already asks for all that
the solver can measure of such a line. Offline, 499 of 502 divisions of the
training lines into objects drew nothing, and the other three, the whole lines,
gave the right output. Of 501 descriptions with one or two things wrong, 54
still gave the right output, and `agentic` notices the other 447, 386 of them by
measuring the cells. The solver's synthesized copies run down the grid, so they
stay `unknown` and are not drawn.

`dataset.746b3537.json` annotates the five exact original training pairs from
`data\training\746b3537.json`, in order, followed by its test pair at the same
level, in the single canonical `dataset\dataset.746b3537.json`, twenty-two band
instances in total (3, 3, 4, 3, 4, and 5 per pair). Every input retains its
original canvas, 3 by 3, 3 by 3, 3 by 5, 4 by 2, 6 by 4, and 4 by 9, rows by
columns, and every output its own, 3 by 1, 1 by 3, 1 by 4, 3 by 1, 4 by 1, and
1 by 5, with their colors and positions; no grid has a zero cell. Each input is
filled from edge to edge by bands of one color, stacked from top to bottom in
the first, fourth, and fifth training pairs and side by side in the other
pairs. Each object is one whole band, the figure seen first, one to three rows
or columns thick, listed in reading order. Each output keeps one cell of every
band, in the bands' order: a band loses its thickness and its length and keeps
its color and its place among the others. Two bands may share a color, as in
the first training pair, where color 1 lies on both sides of color 2 and gives
the output two cells, so one object per color would lose a band. The training
pairs alone also fit dropping every row and column that repeats the one before
it; the rules speak of the bands instead, the figures seen first, a choice
fixed from the training pairs before the test pair was read. The class takes
the standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`,
then `color`, the one thing that a cell keeps of its band, and two counts,
`color_count` and `piece_count`. No rule reads `color`, as in
`dataset.9af7a82c.json` and `dataset.d631b094.json`, but with it an output
state describes its cell completely. Since 24-Dec-2026 no implementation names
a kind. It says only what its object has, as in
`o6fd7eb7abf54 is Object(x=1, y=0, width=2, height=3, orientation=0, volume=6, color=3, color_count=1, piece_count=1)`
for the thick band of the third training input, and the rules decide what the
object is, as the paragraphs on kinds above describe. One piece of one color
is of the kind `l9100`, a single shape, whichever way its band runs, so no
label tells the two directions apart. One class-level `if`,
`if $Object.kind is l9100:`, states the transformation. A band's place is the
number of bands that start before it:
`$Object.x is count other in Object: other.x@first < $Object.x@first`, the count
description of [NUC 235](../docs/nuc-0235.md), and the same for `y`. The two
statements cover both directions without a case for either: stacked bands all
start in column 0, so `x` is 0 and `y` is the band's rank from the top, and for
bands side by side it is the other way round. The `@first` anchors read where
the bands start in the input, because the same statements move them: counting
the live positions gives the right places only when the bands are created in
reading order. `width` and `height` become 1, `orientation` 0, and
`$Object.volume is $Object.width * $Object.height` counts the one cell. The six
statements share one block because separate `if` rules with the same condition
text replace each other. The rules create one property, `kind`, which every
output state holds and no input state does. They give the same states in every
creation order of the bands and in every order of the rules. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with all of the same pair's implementations together,
followed by `Object[:]`, so every place counts all bands of its pair. Input
masks retain each pair's full input canvas and output masks its full output
canvas, padded with `0` outside the band or its cell; merging them reproduces
each pair's input and output. `output_canvas` is `FIT`, because each output is
the bounding box of its cells, smaller than the input canvas that `EXACT`
keeps. Orientation follows each state's own shape: a band one row high is a
horizontal line without a head, 90; a band one column wide is a vertical one,
0; a thicker band is a block, 0, whichever way it runs; and every output state
is a single cell, a point, 0, which `$Object.orientation is 0` sets for the
seven bands that start at 90. The kinds in the rules are bare words, so the
dataset's only quotes are its three error messages. The test pair is annotated
by the same rules.

The two counts ask for what tells a band from a wrong cut of its grid. One
object for each color would take both color-1 bands of the first pair as one
object, which lies in two pieces, and an object that covers neighboring bands
has several colors. Neither gets the kind of a band, which triggers
`throw 'Object {{$Object.id}} must be one piece of one color'`. When such an
object is described as one piece of one color all the same, its box still
contradicts its volume unless it fills the box:
`throw 'Band {{$Object.id}} must fill its box'`. The whole rows or columns of
the five training inputs can be grouped into objects in 280 ways, of which 5
are right. Offline, the rules refuse 270 of the 275 wrong ones when every count
is true, and 216 when every object is called one piece of one color; until this
form they refused none. The 5 that pass with true counts cut a thick band into
thinner ones, which no rule tells from separate bands. With untrue counts,
objects of several colors that fill their box pass as well, because no rule
compares cells. In the paid runs of `static`, the model drew the whole test
grid as one object seven times. The earlier form accepted it in five runs, and
all five were wrong; this form refused it in the other two. The
[record](docs/ARC-NUC-746b3537.md#versions-1-and-2) has every run.

The validation rule
`if any other in Object: other.x@first is not $Object.x@first and other.y@first is not $Object.y@first:`
holds all bands to one row or one column of starting points, because only
then is the number of earlier bands a place. Four blocks arranged two by two
break it: each block of the second column would count both blocks of the first
and land in column 2, leaving column 1 empty. Such an object triggers
`throw 'Band {{$Object.id}} must start in the same row or column as every other band'`.
The check compares only starting points, so it also holds for copies that move
together and turn about their own top-left corners. Such copies no longer reach
both edges of their canvas, so no rule asks a band to run from edge to edge.

`dataset.74dd1130.json` annotates the four original training pairs from
`data\training\74dd1130.json`, in order, followed by its test pair, five
mosaic instances in total, one per pair. Every input and output retains its
original 3 by 3 canvas, colors, and positions, and no grid has a zero cell.
Each input is one mosaic of 9 cells that fills its canvas, in three
colors: 1, 2, and 5; 2, 5, and 6; 5, 8, and 9; and 1, 2, and 6 in the
training pairs.
Each object is that whole mosaic, the figure seen first, whose 3 by 3 box
spans the canvas from its origin, 0 and 0. Each output mirrors the
whole mosaic across its main diagonal, the line from its top-left corner to
its bottom-right corner, so the cell in row r and column c moves to row c and
column r: each input row becomes the output column of the same index, read
top to bottom as the row reads left to right, the three cells on the diagonal
stay in place, and every color keeps its cell count. The flip across the main
diagonal is the only one of the square's eight turns and mirrors, the
identity included, that reproduces any training pair: no training mosaic
looks the same after a quarter turn, a half turn, a mirror across either
center line, or a flip across either diagonal, and the flip across the other
diagonal, from the top-right corner to the bottom-left, reproduces none. No
turn reproduces a training output, so `orientation`, a clockwise angle from
north, cannot state the change: a mirror reverses the mosaic's handedness,
which no turn does. The class takes the optional `kind` first, then only
the standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`.
`width` and `height` are the column and row counts of the input mask's
nonzero bounding box, and `volume` the number of its nonzero cells,
3, 3, and 9 in every pair, so each implementation passes
`width=3, height=3` right after `y`. Every implementation passes `kind=l9100`
first, so no instance takes the default. The class takes no color, parts
list or canvas size: the mosaic's cells travel in its masks, and its box
gives its mirror axis. One `if` case, `if $Object.kind is l9100:`, reads the
kind without an `@first` anchor because no rule rewrites it. It gives every
mosaic of kind `l9100`, and no other object, the property `mirror_axis`,
which is absent before the rules run: the line the mosaic is mirrored across,
read from the mosaic's input box with `@first` anchors rather than stated as a
constant,
`{start: {x: $Object.x@first, y: $Object.y@first}, end: {x: $Object.x@first + $Object.width@first - 1, y: $Object.y@first + $Object.height@first - 1}}`.
`start` is the box's top-left cell and `end` its bottom-right cell, as canvas
columns and rows, so the axis is the mosaic's own main diagonal wherever its
box lies, from 0 and 0 to 2 and 2 for every flip, and the cells on it stay in
place. A constant bearing, `135`, the angle that the convention for straight
lines without a head gives the diagonal that falls to the right, would
reproduce every training output as well, but it is the same number for every
mosaic and gives only the axis's direction, not where the line lies. The
canvas's diagonal, from 0 and 0 to `canvas_width - 1` and
`canvas_height - 1`, gives the same ends in every training pair too, because
every mosaic fills its canvas, but it reads the canvas rather than the figure.
The rules leave `x` and `y` unchanged: a flip across its own diagonal keeps a
square box in place. Two further rules, `$Object.x is $Object.y@first` and
`$Object.y is $Object.x@first`, which swap the box's origin as a flip across the
canvas's diagonal does, would reproduce every training output as well, but
every mosaic's origin is 0 and 0, so those rules would only return the input
origin; the rules state the flip alone, a choice fixed from the training pairs
before the test pair was read. Each training grid holds a single mosaic and
shows no relation between objects, so no population operation appears. The
rules create no other property and leave `x`, `y`, `width`, `height`,
`orientation`, and the kind unchanged, because the flip keeps the square box's
size and `mirror_axis` carries it, so each output state adds only
`mirror_axis` to its input state's keys, as
`{"end":{"x":2,"y":2},"start":{"x":0,"y":0}}` in every pair, its keys
in the runtime's order. The case gives the same states when declared after the
instances. A mosaic with the default `default` or an invented kind such as
`l5555` does not match the case, so no rule touches it: it gains no
`mirror_axis`, its output state equals its input state, and the rules raise no
error and need no rule for other kinds. Native snapshots start with the
pair's `canvas_width` and `canvas_height`, and output snapshots are captured
with the pair's implementation followed by `Object[:]`. The kind `l9100` is a
single shape, as in `dataset.28bf18c6.json` and `dataset.3c9b0459.json`, in
both states. Input
masks retain each pair's full-size 3 by 3 input canvas and output masks the
complete 3 by 3 output; with one mosaic per grid, each mask equals its pair's
grid, and merging them reproduces each pair's input and output. Each output
state's `x`, `y`, `width`, and `height`, 0, 0, 3, and 3, are the mirrored
mosaic's nonzero bounding box in its output mask. `output_canvas` is `EXACT`
because each output keeps its input's 3 by 3 canvas; `FIT` would frame the same
grids, because no grid has a zero cell to crop. Orientation is 0 in both
states: each mosaic, every cell of its box colored, is neither a line, a
corner, nor a chevron, and a mirror is not a turn, so `mirror_axis` states the
flip. The test pair follows the training pairs at the same level and is
annotated by the same rules.

The declarations open with the validation rule
`if $Object.width is not $Object.height:`, which holds every mosaic to a square
box: its mirror axis runs from the box's top-left corner to its bottom-right
corner, a diagonal that turns rows into columns only in a square. A nonsquare
box triggers `throw 'Object {{$Object.id}} must have a square input box'`.
No rule changes `width` or `height`, so the condition reads them live.

`dataset.75b8110e.json` annotates the five original training pairs from
`data\training\75b8110e.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.75b8110e.json`, twenty-four picture instances
in total, four per pair. Every input retains its original 8 by 8 canvas, and
every output its original 4 by 4 canvas, cell for cell. Each input shows a
picture in each quarter, with no line between them: color 4 in the upper left, 5
in the upper right, 6 in the lower left, and 9 in the lower right. The output
lays the quarters over each other, 5 on top, then 6, then 9, and 4 at the
bottom.

The training pairs settle this. Every combination of pictures on one place
occurs, always with the same color, and of 98,304 ways to turn or mirror the
quarters and to order them, this one alone gives all five outputs. The pairs
leave open whether the order goes by color or by place, because each color keeps
its quarter. In `dataset.cf98881b.json` the order runs from left to right. Here
it follows no direction, so the rules go by color: the list in the rule for
`layer`, shown with the kinds above, is the order itself.

The objects are the four pictures, of 4 to 12 cells each in a box 3 or 4 columns
wide and 3 or 4 rows high. The big picture, four whole pictures that slide onto
each other, falls short as it does for `dataset.cf98881b.json`, so each object
also lists its cells in `points`. The first object is
`o338c6a375a9a is Object(x=0, y=0, width=3, height=4, orientation=0, volume=6, color=4, points=[[0, 0], [1, 0], [0, 1], [1, 1], [2, 2], [1, 3]])`.
One case moves and covers the pictures:

```nuc
if $Object.kind is l9100:
    $Object.points is those point in $Object.points@first.map(point => [Math.ceil(point[0] % (canvas_width / 2)), Math.ceil(point[1] % (canvas_height / 2))]): none picture in Object: picture.layer > $Object.layer and point in picture.points
```

It slides each quarter onto the first and keeps the places that no higher
picture shows. Five more statements take the box and the volume from the list,
as in that dataset, so each output state lists exactly what its picture shows.
Color 4 shows nothing in the fourth and fifth training pairs: its list is empty,
its volume 0, and its box `null`. `Math.ceil` changes nothing on these grids. It
serves grids with an odd number of rows or columns, such as the solver's
synthesized copies, which all validate.

The rules create `layer` and `kind`, keep the orientation, 0 for every picture,
and give the same states in every order. They were fixed from the training pairs
before the test pair was read, and they annotate it unchanged. `output_canvas`
is `FIT`, and in every pair the cells reach all four edges of the quarter.

The validation rule asks for a color with a layer and for one point per cell.
Its message is the dataset's only quote. Offline, it refused the 361 of 630
divisions of the training grids in which an object has several colors, and all
others gave the right output. Of 500 wrong descriptions it refused 151, and 234
still gave the right output. Of the last 115, `agentic` notices 38 on any input
and 73 only by the output of a training pair. It misses four, with a point in a
wrong place.

`dataset.760b3cac.json` annotates the three original training pairs from
`data\training\760b3cac.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.760b3cac.json`, eight figure instances in
total, two per pair. Every input and output retains its original canvas of 6
rows and 9 columns, cell for cell. Each input shows two figures in its middle
three columns: one of color 8 and, below it, one of color 4, a bar with a foot
and one raised end. In the output both stay, and the upper figure gains its
left-right mirror image right beside it, on the side of the raised end.

The training pairs settle this. Of 1,344 ways to add one more copy of either
figure, turned or mirrored, anywhere in the grid, no other gives all three
outputs. The raised end tells the side, because it is all that changes in the
lower figure. One thing stays open, because every figure stands in the middle
three columns: an image past the left edge would get a negative `x`, which
`agentic` reports, and one past the right edge would widen the canvas.

Each object is a whole figure, all cells of one color, so nothing finer is
needed. None of the numbers that the solver measures tells where the raised end
lies, so the class adds `top_x`, the column of the figure's first cell, read row
by row and counted from the corner of the grid as `x` is, as in
`o1e5835f5b75e is Object(x=3, y=3, width=3, height=3, orientation=0, volume=5, top_x=5)`
for the lower figure of the second training pair. `orientation` is 0 for every
figure, as for the same outline in `dataset.fafffa47.json`. One
`if $Object.kind is l9100:` adds the mirror image:

```nuc
$Object.mirror_direction is left if any pointer in Object: pointer.kind is l9389 and pointer.top_x is pointer.x else right
$Object.x is $Object.x@first - ($Object.width@first if $Object.mirror_direction is left else 0)
$Object.width is 2 * $Object.width@first
$Object.volume is 2 * $Object.volume@first
```

`mirror_direction`, as in `dataset.4c4377d9.json`, says where the new half lies
and that it is a mirror image. `x` reads it and has to follow it. The rules
create `kind` and `mirror_direction` and leave `top_x` as the place in the
input. They give the same states in every order of the rules and of the objects.
They were fixed from the training pairs before the test pair was read, and they
annotate it unchanged. The masks and the snapshots are as in
`dataset.88a62173.json`. `output_canvas` is `EXACT`, because each output keeps
the empty columns beside its figures.

The validation rule, that of `dataset.bdad9b1f.json`, requires each object to be
the only one of its kind, because the parts of a figure would each be mirrored
over an edge of their own. Offline, the rules refused 464 of 504 divisions of
the training grids into objects, and only the two whole figures gave the right
output. Of 602 descriptions with something wrong, they refused 47, and 209 still
gave the right output. `agentic` notices 314 of the other 346 by measuring the
cells and 26 by the output of their training pair, but on a test input nothing
would notice a wrong `top_x`. The solver's synthesized copies turn the lower
figure, and all three validate, mirrored to the right.

`dataset.77fdfe62.json` annotates the three original training pairs from
`data\training\77fdfe62.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.77fdfe62.json`, twenty-four instances in
total, six per pair. Every input retains its original canvas of 8, 6, 8, and 10
rows and as many columns, and every output its own, four rows and four columns
smaller. In each input a frame of color-1 lines, the second and the second last
row and column, encloses a color-8 picture of 8, 3, 11, and 17 cells, and a cell
of another color lies in each corner of the grid. The output is the picture
alone, each quarter in the color of the corner cell on its side.

The first training pair settles this alone: of 51,200 ways to turn or mirror the
field inside the frame, to divide it by one row and one column, and to give each
part the color of a corner cell, only one gives its output. The pairs leave open
to which side the middle row or column of an odd field belongs, and, because
each picture reaches all four edges of its field, whether the quarters are those
of the grid, which the rules take, or of the picture's own box. No pair shows a
corner cell of color 1 or 8, which the rules would misread.

```nuc
if $Object.kind is l3397:
    $Object.color is Object.filter(corner => corner.kind is l7544).sortBy(corner => corner.y * canvas_width + corner.x).map(corner => corner.color).chunk(2)
    $Object.middle is [canvas_width / 2 - 2, canvas_height / 2 - 2]
    $Object.x is $Object.x@first - 2
    $Object.y is $Object.y@first - 2
else:
    $Object.volume is 0
```

The picture is one object, the figure seen first. Its quarters as objects would
give the same outputs, but no input shows them apart. `color` becomes the four
colors as they lie, such as `[[2, 3], [4, 6]]`, like the `corner_colors` of
`dataset.a9f96cdd.json`, and `middle` the column and the row of the output where
the right and the lower quarters begin. The rules create `kind` and, for the
picture alone, `middle`, and give the same states in every order. `orientation`
stays, 315 for the second picture, a corner shape, and otherwise 0. The rules
were fixed before the test pair was read, and they annotate it unchanged.
`output_canvas` is `FIT`, and the only quote is the message of the kind
validation.

Offline, the rules gave the right output for all 187 of 551 divisions of the
training grids in which each object has one color, and refused the other 364. Of
500 descriptions with one thing wrong they refused 87, and 267 still gave the
right output. `agentic` notices 128 of the other 146 on any input, but not, for
example, a corner cell described twice or without its color. Its synthesized
copies validate for all three pairs.

`dataset.794b24be.json` annotates the ten original training pairs from
`data\training\794b24be.json`, in order, followed by its two test pairs,
twelve pattern instances in total, one per pair. Every input and output
retains its original 3 by 3 canvas, colors, positions, and zero cells. Each
input holds a few blue cells of color 1 on a background of zero cells: 1, 2,
2, 2, 1, 3, 3, 4, 4, and 4 cells in the training pairs and 2 and 4 in the
test pairs. Each object is that whole pattern, all the input's color-1 cells,
whether or not they touch, as in `dataset.d631b094.json`: the eighth training
input's four cells lie in three pieces, the ninth's form one zigzag, and the
tenth's are a corner cell and an L-shaped piece. Each output replaces
the pattern with a red tally of color 2, as many cells as the pattern has, in
the canvas's top-left corner: a bar along the top row, filled from the left,
and, once the bar spans the canvas, a stem down from the bar's middle cell. One
cell gives a point, two and three cells a bar of that length, and four cells
a T, the full top row with the middle cell of the second row. Only the number
of cells decides: the second, third, and fourth training patterns, two cells
that touch at a corner in the second and fourth and lie in opposite corners
of the canvas in the third, all give the same bar, and the three four-cell
training patterns all give the same T. The figure seen first is the group of
blue cells, whose count is all that the output keeps, so the whole pattern
changes as one into the whole tally. The training pairs alone also fit one
object per blue cell, each filling the tally's next cell in reading order;
the rules count the whole pattern instead, because no pair ties a blue cell
to a particular red cell. Because every canvas is 3 columns wide and no
pattern has more than four cells, the training pairs alone also fit a bar of
at most three cells on a canvas of any width, and any placement of a fifth
cell; the rules let the bar span the canvas's width, read from the solver's
`canvas_width` as in `dataset.a85d4709.json`, and give every cell beyond the
bar to the stem, choices fixed from the training pairs before the test pairs
were read. The class takes the optional `kind` first, then only the standard
entries `x`, `y`, `width`, `height`, `orientation`, and `volume`. `width` and
`height` are the column and row counts of the pattern's box, the nonzero
bounding box of its input mask, from 1 by 1 to 3 by 3, and `volume` the
pattern's number of cells, which the rules of `dataset.d631b094.json` and
`dataset.9565186b.json` also read. It takes no descriptive property, with no
color, parts list, or canvas size: every pattern is color 1,
which the rules never read. Each implementation passes `kind=l9100` first
and `width` and `height` right after `y`, such as
`kind=l9100, x=0, y=1, width=1, height=1, orientation=0, volume=1` for the
first training input. One `if` case, `if $Object.kind is l9100:`, turns a pattern
of kind `l9100`, and no other object, into the tally with six rules,
which share the case because separate `if` cases with the same condition text
replace each other. The condition reads the live kind, which never changes,
because no rule assigns `kind`, so each pattern keeps its input kind in its
output. `$Object.fill_color is 2`
introduces `fill_color`, which is absent before the rules run, because the
tally is red whatever the pattern. `width` is
`min of [$Object.volume, canvas_width]`, the noun form of the list query
`min` from [NUC 75](../docs/nuc-0075.md): the bar holds the first cells, up to
the canvas's width. `height` is `1 + $Object.volume - $Object.width`: the bar's
one row and one row for each cell beyond the bar, which the stem holds. That
rule reads the bar's `width` as the width rule sets it, not the pattern's
input width, so it takes no `@first` anchor, and no rule rewrites
`volume`. `orientation` is
`90 if $Object.height is 1 and $Object.width > 1 else 0`, the conditional
expression of [NUC 59](../docs/nuc-0059.md) with the comparison `is` of
[NUC 86](../docs/nuc-0086.md), the spelling of `==`: a tally one row high
and more than one cell wide is a bar, which lies along its row at 90, and
every other tally, a single cell or a T, is 0. It reads the tally's `width`
and `height` as their rules set them, never the pattern's input
orientation, which the tally does not keep. The case gives the same states
when it is declared after the instances, but its rules keep their order:
Nucleoid runs an `if` body from top to bottom, so the `height` rule reads the
`width` that the rule before it sets, and the `orientation` rule the `width`
and `height` set before it. In reverse order they would read the pattern's
input box instead, and seven of the twelve output states would
change. `$Object.x is 0` and `$Object.y is 0` move the
tally to the canvas's top-left corner, wherever the pattern lies, which
changes `x` in the fourth and fifth training pairs and the first test pair,
and `y` in the first training pair. Each grid holds a single pattern and
shows no relation between objects, so no population operation appears; the
count is the pattern's own scalar. The rules create no other property, so
each output state adds only `fill_color` to its input state's keys,
keeps its input kind, and its `width` and `height` are the tally's box:
1 and 1, 2 and 1, 3 and 1, or 3 and 2. A pattern with the default `default`
or an invented kind such as `l5555` does not match the case and keeps its
input state, so the rules raise no error and need no rule for such kinds.
Native snapshots start with the pair's
`canvas_width` and `canvas_height`, and output snapshots are captured with the
pair's implementation followed by `Object[:]`. Kinds identify the geometry:
`l9100` is a single shape, as in `dataset.28bf18c6.json` and
`dataset.d631b094.json`, which each pattern keeps as its tally's kind: a bar
along the top row filled from the left up to the canvas's width, with the
remaining cells as a stem down from the bar's middle cell, a T once it has a
stem. Input masks retain each pair's full-size 3 by 3 input
canvas and output masks the complete 3 by 3 output, padded with `0` outside
the pattern and the tally; with one object per grid, each mask equals its
pair's grid, and merging them reproduces each pair's input and output. Each
output mask's nonzero bounding box and number of nonzero cells equal its
output state's `x`, `y`, `width`, `height`, and `volume`: the tally's box from
0 and 0.
`output_canvas` is `EXACT` because each output keeps its input's 3 by 3
canvas, including the empty bottom row that `FIT` would crop from every
output. Each state's orientation follows its own
shape. In the input, a single cell is a point, 0, in the first and fifth
training pairs; two cells that touch at a corner form a diagonal line, which
rises to the right, at 45, in the second training pair and falls to the
right, at 135, in the fourth; the seventh training pattern is a corner of
three cells, which points toward its bottom-right vertex, at 135; and every
other pattern, whose cells lie apart or form no line or corner, is 0. In the
output, the tally is a point, 0, for one cell, a horizontal bar, 90,
for two or three cells, and 0 as a T, which is neither a line nor a corner.
The test pairs follow the training pairs at the same level and are annotated
by the same rules.

The declarations open with the validation rule
`if $Object.volume > canvas_width + 1:`, which holds every pattern to at most
one cell more than the canvas width: the rules below lay its cells out as a top
row as wide as the canvas and then one cell below it, so a larger count has no
place. A larger pattern triggers
`throw 'Object {{$Object.id}} exceeds a full row by more than one cell'`.
No rule changes `volume`, so the condition reads it live.

`dataset.7b7f7511.json` annotates the three original training pairs from
`data\training\7b7f7511.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.7b7f7511.json`, eight tile instances in total,
two per pair. Every grid retains its original canvas, colors, and positions, and
none has a zero cell. The inputs are 4 by 8, 3 by 6, and 6 by 2, rows by
columns, in the training pairs and 8 by 3 in the test pair, and the outputs 4 by
4, 3 by 3, 3 by 2, and 4 by 3. Each input shows one tile of three or four colors
twice, without a gap: side by side in the first two training pairs, and one
above the other in the third and in the test pair. Each output is that tile,
once. The figure seen first is the whole picture. As one object it could follow
a rule that halves its longer side, which reproduces all three training pairs.
But none of a picture's numbers says that it shows anything twice, so such a
rule would halve every other picture as well, and it would halve the wrong side
when a tile more than twice as high as wide stands twice side by side. The
objects are therefore the two tiles that the picture is made of, listed from
left to right or from top to bottom. Each is a whole figure, and what the pairs
show is a relation between the two, that the second repeats the first, so no
finer object is needed. The class takes no `kind`. It takes `x`, `y`, `width`,
`height`, `orientation`, and `volume`, then `parts` as its only descriptive
property: the colors of the tile's cells in reading order, as in
`o79ff8792f649 is Object(x=0, y=3, width=2, height=3, orientation=0, volume=6, parts=[2, 3, 3, 2, 4, 4])`
for the second tile of the third training pair. The measured numbers can say
that two objects have the same size, but not that they look alike. The upper and
the lower half of the first training grid have the same size too, and even the
same number of cells of each color, but their `parts` differ. The rules decide
the kind by comparing the tiles, in the one statement that the paragraphs on
kinds above show. `l9389`, the region that stays, as in `dataset.b1948b0a.json`,
is the first tile, and `l4098`, a repeated figure, as in
`dataset.88a62173.json`, the second. The statement names no direction, so it
holds whether the tiles stand side by side or one above the other. A second
rule, `$Object.volume is $Object.volume@first if $Object.kind is l9389 else 0`,
lets the first tile keep its cells and leaves every other object none, so it is
not drawn. It is one conditional value and not an `if` case, because the rules
run as each tile is added: the first tile is `unknown` until its twin follows,
and a class-level `if` keeps its effect when its condition later turns false, so
a case that emptied every other object would leave the first tile empty for
good. Either tile would give the same picture. The first one stays because it
already lies at the output's origin, so no rule moves anything, and its output
state differs from its input state only in `kind`. The rules create that one
property and change only the `volume` of the second tile. They give the same
states in every order of the rules and of the tiles, with the rules declared
before or after them. Native snapshots start with the pair's `canvas_width` and
`canvas_height`, and output snapshots are captured with all of the same pair's
implementations together, followed by `Object[:]`. Input masks retain each
pair's full-size input canvas and output masks the complete output, each padded
with `0` outside its tile. The output mask of the second tile is empty, and
merging the masks reproduces each pair's input and output. `output_canvas` is
`FIT` because each output is one tile, half of the canvas that `EXACT` keeps,
and a filled tile reaches all four edges of the output. Orientation is 0 in both
states, because a tile is neither a line, a corner, nor a chevron, and no tile
is turned. The objects, the deciding properties, the rules, and the canvas mode
were fixed from the training pairs before the test pair was read, and the same
rules annotate it. The kinds are bare words and the class has no default, so the
message of the validation rule is the dataset's only quote.

The rules ask for exactly one twin because every training input shows its tile
exactly twice. The pairs leave open what becomes of a tile shown three times,
and the rules refuse such a grid. If any twin were enough, they would also
accept a training grid that is cut into single cells, where many cells are
alike, and draw a wrong picture. With exactly one, the way a tile is cut matters
less: cut into its rows, its columns, or the cells of each color, each training
tile still comes out whole, because every piece has its one twin in the other
tile.

The validation rule
`if $Object.kind is not l9389 and $Object.kind is not l4098 and Object.sum(tile => tile.volume@first) is canvas_width * canvas_height:`
follows the rule that decides the kind and refuses an object without exactly one
twin. It triggers
`throw 'Object {{$Object.id}} must look like exactly one other object on its canvas'`.
The last condition asks whether the objects fill the canvas, as in
`dataset.662c240a.json`, so the rule waits until the second tile is there. The
rule names both kinds instead of asking for `is unknown` because an
implementation that leaves out its `parts` or its place gives both tiles the
kind `null`. No rule holds the length of `parts` against the volume, as other
datasets do with such a list: a list with a color too few or too many differs
from its twin's, and two lists with the same mistake still find each other.
Offline, the rules refused all of 1,500 random divisions of the training grids
into objects, 500 of each grid, with each object described by its own cells.
Without the validation rule, 867 of these would draw a wrong picture and the
others nothing. The rules were also run on 807 descriptions of the six training
tiles with something wrong: a number, the orientation, or the parts, two numbers
swapped, one property left out, a kind named, the canvas given as the box, a
tile left out, described twice, or joined with the other, or the grid cut into
objects in another way. They refuse 399, and 320 still give the right output. Of
the 457 with wrong parts, they refuse the 342 in which the two lists differ, and
the other 115 give the right output. Of the 38 other cuts, they refuse 24, among
them single cells and the two halves that differ, and the other 14 give the
right output, because each piece has exactly one twin. The remaining 88 draw
nothing, or give the first tile no size or one that does not fit its cells.
`agentic` notices 79 of these on the training pairs, by measuring the tiles or
with its training checks. The last 9 leave out the width, the height, or the
volume of the first tile, so nothing holds its drawing against that number.

`dataset.7fe24cdd.json` annotates the three original training pairs from
`data\training\7fe24cdd.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.7fe24cdd.json`, four picture instances in
total, one per pair. Every input retains its original 3 by 3 canvas and every
output its original 6 by 6 canvas, cell for cell. Each input holds one picture
of two or four colors that reaches all four edges of its grid, with 7, 9, and 5
cells in the training pairs and 8 in the test pair. Each output shows the input
grid four times around its bottom-right corner, as in `dataset.46442a0e.json`:
as it is in the top left, and turned by one more quarter turn clockwise in the
top right, the bottom right, and the bottom left. The first two training pairs
each settle this alone, against the 4,095 other ways to turn or mirror the four
copies. Each object is that whole picture, and since it turns as one, no finer
object is needed.

The class, the masks, the snapshots, the kind `l9100`, and the output canvas,
`EXACT`, are as there, and so are the rules, which create `kind` and
`orientations`, with one statement more: `$Object.orientation is 0`. Two
training pictures have empty cells, and such a picture can be a line or a
corner, which points somewhere. The figure of its four copies looks the same
after every quarter turn and points nowhere. `orientation` is 0 in both states
of every pair, but the statement makes the rules right for all 511 outlines that
a 3 by 3 grid can hold, instead of 450. It also keeps a wrong `orientation`,
which the solver does not measure, out of the output state. The pairs leave open
whether a picture turns around the grid's corner or its own; the rules take the
grid's. They were fixed from the training pairs before the test pair was read,
and they annotate it unchanged.

The dataset has no validation rule. On a square grid, as in every pair, its
rules assume nothing that a correctly measured object can break, as for
`dataset.46442a0e.json`; on any other, a figure could start above or left of the
grid, where no canvas grows. Offline, all 929 ways to divide the first and the
third training picture into objects and 500 random ways to divide the second
gave the right output. Of 106 wrong descriptions, 45 still give it and 30 draw
nothing, as for `dataset.62c24649.json`. The other 31 state a wrong volume or
none, which changes no drawing.

`dataset.88a62173.json` annotates the three original training pairs from
`data\training\88a62173.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.88a62173.json`, sixteen figure instances in
total, four per pair. Every input retains its original 5 by 5 canvas and every
output its original 2 by 2 canvas, with their colors, positions, and zero cells.
Each input shows four figures of one color, 2, 1, and 8 in the training pairs
and 5 in the test pair, one in each quarter of the grid, around an empty middle
row and an empty middle column. Three of the figures are alike and the fourth is
unlike them: a corner of three cells that points the opposite way in the first
training pair, a corner among three diagonals in the second, and a diagonal
among three corners in the third and in the test pair. It lies at the bottom
right, at the bottom left, and twice at the top right. Each output is the odd
figure alone. That is how the grid reads as a whole, and the rules say just
that, so each object is one whole figure, listed in reading order, and no rule
looks at a cell. The class takes no `kind`. It takes only the standard entries
`x`, `y`, `width`, `height`, `orientation`, and `volume`, with no color, cell
list, or canvas size, because a figure's cells travel in its masks, as in
`o58cf13b92a6f is Object(x=3, y=3, width=2, height=2, orientation=315, volume=3)`
for the odd figure of the first training pair. The rules decide the kind by
comparing the four figures, in the statement that the paragraphs on kinds above
show: `l5747` is the odd figure and `l4098` a repeated one. Volume and
orientation are enough to compare them by, because the ten shapes that fit in a
2 by 2 quarter have ten different pairs of the two. The volume alone is not
enough: all four figures of the first training pair have three cells. The
orientation alone tells the odd figure apart in every training pair, but it
cannot tell a corner from a diagonal when both have 135, as the corners of the
first training pair and the diagonals of the second do. The solver measures the
volume and not the orientation, but a wrong orientation makes a repeated figure
unlike its doubles. One case, `if $Object.kind is l5747:`, moves the odd figure
to the output's origin with `$Object.x is 0` and `$Object.y is 0`. The other,
`if $Object.kind is not l5747:` with the body `$Object.volume is 0`, leaves
every other figure no cell, so it is not drawn. It asks for `is not l5747`
instead of `is l4098` because an implementation that leaves out the orientation
or the volume gives the kind `null` to its figure and to those compared with it.
The rules create one property, `kind`, and leave `width`, `height`, and
`orientation` unchanged. They give the same output in every order of the rules
and of the figures, declared before or after the instances. Only the place of a
figure that is not drawn can differ: the rules run as each figure is added, so a
figure counts as odd until its first double follows, and it keeps the place 0
and 0 that it got as the odd one. In the recorded states every such figure is at
its input place, because only the first one of a pair waits for a double, and it
lies at 0 and 0 already. Native snapshots start with the pair's `canvas_width`
and `canvas_height`, and output snapshots are captured with all of the same
pair's implementations together, followed by `Object[:]`, so every figure is
compared with its whole pair. Input masks retain each pair's full 5 by 5 input
canvas and output masks the complete 2 by 2 output, each padded with `0` outside
its figure. The output mask of a repeated figure is empty, and merging the masks
reproduces each pair's input and output. `output_canvas` is `FIT`: the composed
canvas starts at the input's dimensions and is cropped to the odd figure, whose
cells reach all four edges of its quarter in every pair. One that did not, such
as a single cell, would lose the quarter's empty edges; no pair shows one.
Orientation is the same in both states, because no figure is turned: 135 for the
repeated corners of the first training pair and the repeated diagonals of the
second, 315 for the repeated corners of the third, and 45 for those of the test
pair, and 315, 225, 45, and 135 for the odd figures. The objects, the deciding
properties, and the transformation were fixed from the training pairs before the
test pair was read, and the same rules annotate it; the kind validation was
added afterwards, because of the wrong descriptions below, and changes no state.
The kinds are bare words and the class has no default, so the messages of the
two rules that throw are the dataset's only quotes.

The validation rule
`if Object.length > 3 and not exactly 1 figure in Object: figure.kind is l5747:`
requires exactly one odd figure. Two would be drawn over each other at the
output's origin, and without one the output would be empty. It waits for the
fourth figure because the rules run as each figure is added: two figures that
are alike have no odd one yet. A group that breaks it triggers
`throw 'Figure {{$Object.id}} must belong to a group in which exactly one figure is unlike the others'`.
The kind validation before it, which the paragraphs on validation above show,
refuses an object that is wider or taller than half of the canvas, such as two
figures described as one. Offline, the rules were run on 1,461 wrong
descriptions of the twelve training figures: with wrong or left-out properties
or a named kind, with a figure left out, described twice, or cut into pieces,
and with two or more figures joined into one object. They refuse 1,150 of them,
among them all 63 with a wrong orientation of one repeated figure and all 42
with joined figures. Another 280 still give the right output, because the odd
figure stays the odd one, as it does with a wrong place, with most wrong
orientations of its own, or with a repeated figure missing. In 6 there is
nothing to draw, because the odd figure is missing or has the volume 0;
`agentic` notices both when it measures the cells. The last 25 give a wrong
output: 24 give two figures of the first training pair, where every volume is 3,
orientations that make another figure the odd one, and one cuts the odd corner
of the second pair into a single cell and a diagonal like the other three. No
rule notices these, only the comparison with the training output.

`dataset.8be77c9e.json` annotates the three original training pairs from
`data\training\8be77c9e.json`, in order, followed by its test pair, four
pattern instances in total, one per pair. Every input retains its original
3 by 3 canvas and every output its original 6 by 3 canvas, 6 rows of 3
columns, with their colors, positions, and zero cells. Each input holds one
pattern of color-1 cells on a background of zero cells: 5, 4, and 2 cells in
the training pairs and 2 in the test pair. Each object is that whole pattern,
the figure seen first, whether or not its cells touch: the second training
pattern's top-right cell touches the rest only at a corner, and the test
pattern's two cells do not touch at all; the same rules would mirror each
separate piece as well. Each output stacks the whole input grid over
its top-bottom mirror image on a canvas twice as tall: the input reappears
unchanged in the top three rows, and its row r reappears as row 5 - r, so the
output reads the same from the bottom up as from the top down. Each
pattern is therefore joined by its mirror image across the canvas's bottom
edge, the line between rows 2 and 3, and keeps its color, its columns, and its
place. The
mirror line is the canvas's edge, not the pattern's own: the first training
pattern lies in the top two rows above an empty bottom row, so its mirror
image lies in the bottom two rows of the output, two empty rows below it,
while mirroring across the pattern's own bottom edge, which doubles its
height, reproduces only the second and third training pairs, whose patterns
reach the canvas's bottom edge. Repeating the grid below without mirroring it
reproduces no training output, and neither does a half turn of the grid
placed below, because no training grid is left-right symmetric. These choices
were fixed from the training pairs before the test pair was read. The class
takes the optional `kind` first, then the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, in that order, where `width` and
`height` are the column and row counts of the pattern's box, the nonzero
bounding box of its input mask: 3 and 2 for the first and second training
patterns and the test pattern, and 1 and 2 for the third training pattern;
`volume` is the number of the pattern's
cells. It takes no descriptive property, with
no color, parts list, or canvas size, because the rules need none: the
pattern's cells travel in its masks, and the rules read the canvas's height
from the solver's `canvas_height`. Each implementation passes `kind=l9100`
first and `width` and `height` right after `y`, such as
`kind=l9100, x=0, y=0, width=3, height=2, orientation=0, volume=5` for the
first training input. No instance takes the default.
One class-level conditional, `if $Object.kind is l9100:`, selects every pattern of
kind `l9100`, a single shape, and the two rules of
its body turn each of them into the figure it forms with its mirror image.
`$Object.height is 2 * (canvas_height - $Object.y@first)` grows the box down to the
mirror image of its top row: twice the distance from the pattern's top row to
the canvas's bottom edge, so the mirror line lies at the box's center. That
gives 6 rows for the first training pattern, which starts on the top row, and
4 for the others, which start one row down. The rule reads the canvas's height
as `dataset.d037b0a7.json` grows its bars with `canvas_height - $Object.y@first`,
anchored with `@first` to read the pattern's input row, as there, although no
rule moves `y`. `$Object.volume is 2 * $Object.volume@first` counts the pattern's
cells with their mirror images. The condition reads the live kind, which never
changes, because no rule assigns `kind`, so each pattern keeps its input kind in
its output. The two rules share
one conditional because separate `if` rules with the same condition text
replace each other, as the [language reference](../docs/README.md#conditionals)
states, so a conditional per rule would keep only the last rule. The rules
leave `x`, `y`, `width`, and
`orientation` unchanged, because the mirror image keeps the pattern's columns
and the figure starts on the pattern's top row. They state no `mirror_axis`,
the property of `dataset.74dd1130.json`: the box grows only in `height`, down,
so an axis would restate it. Each grid holds a single pattern and shows no relation between objects,
so no population operation appears. The rules give the same states with the
body's rules in reverse order and with the conditional declared after the
instances. They create no property, so the input and output states of every
pair share the same keys and differ only in `height` and
`volume`.
A pattern of a kind that the conditional does not name, such as the
default `default` of an implementation that leaves out `kind`, or an invented
kind such as `l5555`, keeps its input state, and the rules raise no error.
Native snapshots start with the pair's `canvas_width` and `canvas_height`, and
output snapshots are captured with the pair's implementation followed by
`Object[:]`. Kinds identify the geometry: `l9100` is a single shape, as in
`dataset.28bf18c6.json` and `dataset.25ff71a9.json`, which each pattern keeps
when it grows into its figure. Input
masks retain each pair's full-size 3 by 3 input canvas and output masks the
complete 6 by 3 output,
with zero cells padded `0`; with one pattern per grid, each mask equals its
pair's grid, and merging them reproduces each pair's input and output.
`output_value.x` and `output_value.y` record the figure's nonzero bounding-box
origin, 0 and 0 in the first training pair, 2 and 1 in the third, and 0 and 1
in the second and the test pair.
`output_value.width`/`output_value.height` equal its size. `output_canvas` is
`EXACT`, which keeps the input's 3 columns and grows the composed canvas down
to retain the figure, as in `dataset.017c7c7b.json`, while `FIT` would crop
the empty top row from the second and third training outputs and the two
empty left columns from the third. The composed canvas grows only to the
figure's lowest cell, though, so it reaches the outputs' 6 rows only
when the pattern starts on the top row, as in the first training pair. The
second and third training patterns, like the test pattern, start one row
down, so their outputs end in an empty row that neither mode frames: `EXACT`
composes them 5 rows tall. Framing each output on the world model's
canvas, `canvas_width` columns by twice `canvas_height` rows, needs a solver
change. Orientation is 0 in both states because
the pattern is not turned: its mirror image is part of the figure, not a
turn. The test pair follows the training pairs at the same level and is
annotated by the same rules.

`dataset.8d5021e8.json` annotates the three original training pairs from
`data\training\8d5021e8.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.8d5021e8.json`, four figure instances in
total, one per pair. Every input and output retains its original canvas, colors,
positions, and zero cells: each input has 3 rows of 2 columns and each output 9
rows of 4. Each input holds one figure of a single color, 2, 4, and 2 cells in
the training pairs and 5 in the test pair. Each output shows the input grid six
times, two side by side and three one above the other: as it is on the right of
the middle row, and elsewhere as the mirror image of its neighbors over the edge
between them. The training pairs settle this: of the 4,096 ways to fill the six
places with the grid or a mirror image of it, only this one gives all three
outputs. Each object is the whole figure, whether or not its cells touch, as in
`dataset.8be77c9e.json`, and since it is mirrored as one, no finer object is
needed. The class, the masks, and the snapshots are as in
`dataset.46442a0e.json`, so an implementation states only the standard entries,
as in
`o6beadb75e22b is Object(x=0, y=1, width=2, height=2, orientation=45, volume=2)`
for the third training input.

The rules decide the kind from the place and the box, as the paragraphs on kinds
above describe, and `l9100` is a single shape, as in `dataset.46442a0e.json`.
One `if $Object.kind is l9100:` turns the figure into the one that its six
copies form. `$Object.mirror_directions is [left, up, down]` names the sides on
which mirror images join it, the plural of the property of
`dataset.4c4377d9.json`, because the new box and volume do not tell mirrored
copies from repeated ones. The top-left copy is mirrored both ways, so the free
columns right of the figure give the new `x` and the free rows below it the new
`y`, as for the half turn in `dataset.6150a2bd.json`. `width` is twice the
distance from the grid's left edge to the figure's right end. `height` is the
figure's own plus two grids, because the copies above and below the original are
alike and lie two grids apart. `volume` counts all six copies. These statements
read only input values, so they hold in any order, while `x` and `y` in
`dataset.46442a0e.json` read the new size and have to follow it. `orientation`
becomes 0: the third training figure is a diagonal line at 45, but no figure of
six such copies is a line, a corner, or a chevron. The `else` leaves an object
of no kind without a cell; no pair holds one. The rules create two properties,
`kind` and `mirror_directions`. `output_canvas` is `EXACT`, as in
`dataset.8be77c9e.json`. The third output ends in an empty row that neither mode
frames, so it is composed 8 rows tall, and the score crops both grids. These
choices were fixed from the training pairs before the test pair was read, and
the same rules annotate it. The code holds no quote.

The dataset has no validation rule, because its rules assume nothing that a
correctly measured object can break, and each object is mirrored on its own.
Offline, all 19 ways to divide the training figures into objects gave the right
output, and so did all 63 figures that a grid of this size can hold and 108
grids of other sizes. Of 94 wrong descriptions of the three figures, 34 still
give the right output: all 24 with a wrong or missing orientation, which no rule
reads, the 6 that name a kind, the 3 that describe the figure twice, and one
that takes the whole grid for the box. Another 31 draw nothing, among them all
12 without a place or a size. Of the other 29, 19 state a wrong volume or none,
which changes no drawing, and 10 a wrong place or box. `agentic` refuses these
by measuring, except the 3 without a volume.

`dataset.8e5a5113.json` annotates the three original training pairs from
`data\training\8e5a5113.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.8e5a5113.json`, twelve instances in total,
three per pair. Every input and output retains its original 3 by 11 canvas, 3
rows of 11 columns, with its colors, positions, and zero cells. Each input shows
three square panels side by side, divided by two color-5 walls. A picture of
three other colors fills the first panel, and the other two are empty. Each
output shows the picture in every panel, turned a quarter turn clockwise in the
second and a half turn in the third, so from each panel to the next it turns by
another quarter turn. The training pairs settle this. Of the 64 ways to fill the
two empty panels with a turn or a mirror image of the picture, only this one
gives all three outputs, and no other gives more than one. That is how the grid
reads as a whole, and the rules say just that. The objects are the picture and
the two walls, listed from left to right, and nothing finer is needed. The whole
grid as a single object would fall short, because its walls stay as they are
while its picture is repeated and turned. The empty panels are no objects of
their own: they have no cell in the input, and the walls already stand for them,
since each wall opens one more panel. The class takes no `kind`. It takes only
the standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`,
with no color, parts list, or canvas size, because the picture's cells travel in
its masks, as in
`o44637a6653bb is Object(x=0, y=0, width=3, height=3, orientation=0, volume=9)`
for the picture of the first training pair and
`o8cb1cb4c6270 is Object(x=3, y=0, width=1, height=3, orientation=0, volume=3)`
for the wall beside it. These numbers are the same in every pair, and the second
wall differs from the first only in its `x`, which is 7.

The rules decide the kind from the place, the box, and the volume, in the one
statement that the paragraphs on kinds above show. `l9100`, a single shape as in
`dataset.a416b8f3.json`, is the picture, and `l8001`, a line as in
`dataset.f2829549.json`, is a wall. One case, `if $Object.kind is l9100:`, turns
the picture into the row of pictures. Its first statement introduces
`orientations` as
`(0..=count wall in Object: wall.kind is l8001).map(turn => 90 * turn)`, the
orientation of each picture in the row, from left to right. The range of
[NUC 148](../docs/nuc-0148.md) runs from 0 through the number of walls, which
`count` of [NUC 235](../docs/nuc-0235.md) gives. It therefore holds one number
for each panel, and that number is how many quarter turns the panel's picture
has made. In every pair the list is `[0, 90, 180]`. Every grid has three panels,
so a fixed list would fit the pairs as well, but it would not say why there are
three. `$Object.width is canvas_width` stretches the picture's box over the
whole row, and
`$Object.volume is $Object.volume@first * $Object.orientations.length` counts
the cells of all its pictures, as `dataset.a416b8f3.json` counts those of its
two. No rule transforms a wall, so the walls stay as they are. A last case,
`if $Object.kind is not l9100 and $Object.kind is not l8001:` with the body
`$Object.volume is 0`, leaves any other object no cell, so it is not drawn. It
names both kinds instead of asking for `is unknown` because an implementation
that leaves out `x` or the width gives the kind `null`. No pair holds such an
object. The rules create two properties, `kind` and `orientations`, change only
the `width` and the `volume` of the picture, and give the same states in every
order of the rules and of the objects, with the rules declared before or after
them. Native snapshots start with the pair's `canvas_width` and `canvas_height`,
and output snapshots are captured with all of the same pair's implementations
together, followed by `Object[:]`, because the picture counts the walls. Input
masks retain each pair's full-size input canvas and output masks the complete
output, each padded with `0` outside the object; merging them reproduces each
pair's input and output. The box of the picture is 3 by 3 in the input and 3 by
11, rows by columns, in the output, and the box of each wall is 3 by 1 in both.
`output_canvas` is `EXACT` because each output keeps its input's canvas. The
output's cells fill that canvas, so `FIT` would frame the same grids.
Orientation is 0 in both states, because the picture is neither a line, a
corner, nor a chevron, and a wall is a vertical line without a head. The row as
a whole is not turned, so the picture keeps its 0 there, and `orientations` says
how each picture in the row stands. The objects, the deciding properties, the
rules, and the canvas mode were fixed from the training pairs before the test
pair was read, and the same rules annotate it. The kinds are bare words and the
class has no default, so the message of the validation rule is the dataset's
only quote.

The validation rule
`if $Object.kind is not l9100 and $Object.kind is not l8001 and any other in Object: other.kind is not unknown:`
follows the rule that decides the kind and requires every object to be the
picture or a wall, each in its place. The number of walls gives the number of
pictures, so an object that is neither, such as both walls described as one,
would drop out unnoticed and leave the row short of pictures. It triggers
`throw 'Object {{$Object.id}} must be the picture in the first panel or a wall between two panels'`.
As in `dataset.f2829549.json`, the last condition asks for an object whose kind
is known, so that the rule refuses nothing where no object fits the canvas. That
spares the solver's synthesized copies: they stand on a canvas with a fourth
row, and none of them is four rows high, so every copy stays `unknown` and none
is drawn. Offline, the rules were run on 1,500 random divisions of the training
grids into objects, 500 of each grid, with each object described by its own
cells. They refuse 191 and draw nothing for 1,309, and none gives a wrong
picture, against 191 without the validation rule. The rules were also run on 603
descriptions of the nine training objects with something wrong: a number or the
orientation, two numbers swapped, one property left out, a kind named, the
canvas given as the box, or an object left out, described twice, joined with
another, or cut into pieces. They refuse 366, of which 63 pass the solver's
measuring. Another 105 still give the right output: all 72 with a wrong or
missing orientation, which no rule reads, the 27 that name a kind, the 3 that
describe the picture twice, and the 3 that cut it into two parts that each span
its panel. In 6 nothing is drawn, because the grid is described as one object or
as single cells. The other 126 give a wrong picture, against 492 without the
validation rule. `agentic` refuses 87 of them by measuring the cells, and its
training checks notice 21, which leave out an object or describe a wall twice.
The last 18 leave out a wall's height, the picture's volume, or `y`: the first
two change no drawing, and it refuses the missing `y` on the test input.

`dataset.93b581b8.json` annotates the three original training pairs from
`data\training\93b581b8.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.93b581b8.json`, four tile instances in total,
one per pair. Every input and output retains its original 6 by 6 canvas, cell
for cell. Each input shows one tile of two by two cells in four colors. Each
output keeps the tile and sets a block at each of its corners, as large as the
tile and in the color of the tile's opposite cell, as far as the grid reaches.
The training pairs settle this: of 82,944 ways to give the four corners one
size, one distance from the tile, and the color of a cell each, only this one
gives all three outputs.

Each object is that whole tile, the figure seen first, which grows into one
figure with its corners. No finer object is needed, and a single cell would have
to look for the others to know on which side of the tile it lies. The class, the
masks, the snapshots, and the `else` are as in `dataset.46442a0e.json`.
`$Object.corner_colors is opposite` says where each corner takes its color. In
`dataset.a9f96cdd.json` that property lists four fixed colors. Here they are the
tile's own, so one word stands for them and no object lists its colors. The
figure is three tiles wide and three high, cut off where the grid ends:

```nuc
$Object.x is max of [0, $Object.x@first - $Object.width@first]
$Object.width is min of [canvas_width, $Object.x@first + 2 * $Object.width@first] - $Object.x
```

`y` and `height` follow in the same way. The size comes after the place because
it reads the new one. The corners fill every cell of that box outside the tile's
own columns and rows, so `volume` grows by the added width times the added
height, to 20, 13, and 20 cells in the training pairs and 16 in the test pair.
The box would be too large only on a grid exactly as wide or as high as the
tile, which no pair has. The rules create `kind` and `corner_colors`, and
`orientation` is 0 in both states. `output_canvas` is `EXACT`, because the
second output leaves its last row and column empty. The rules were fixed from
the training pairs before the test pair was read, and they annotate it
unchanged.

The dataset has no validation rule, because one that refused a part of a tile
would only restate the kind. Offline, all 42 other ways to divide the training
tiles into objects draw nothing. With no output to compare, `agentic` would miss
that on the test input. Of 199 descriptions of the tiles with one thing wrong,
39 still give the right output and 127 draw nothing. The other 33, with a wrong
place, draw a wrong picture, and `agentic` refuses them by measuring. Its
synthesized copies all come out right, because the change moves and turns with
the tile.

`dataset.94f9d214.json` annotates the four original training pairs from
`data\training\94f9d214.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.94f9d214.json`, ten figure instances in total,
two per pair. Every input retains its original 8 by 4 canvas, 8 rows of 4
columns, and every output its original 4 by 4 canvas, with their colors,
positions, and zero cells. Each input shows a color-3 figure in the upper half
of the grid and a color-1 figure in the lower half, without a wall between them.
Each output is one half of the grid: it lays the lower half over the upper one
and paints color 2 every cell that both figures leave empty, while every other
cell is 0. The training pairs settle this. Of 1,024 explanations, every turn and
mirror image of either half combined with each of the 16 ways to paint a cell by
which of the two figures cover it, only this one gives all four outputs, and no
other gives more than two. That is how the grid reads as a whole, and the rules
say just that. Two simpler forms of it fall short, as they do in
`dataset.f2829549.json`. The formulation of `dataset.dae9d2b5.json`, which
slides one figure onto the other and lets the solver merge their masks, only
adds cells, so it gives the union of the two figures and never the cells that
neither covers. The whole grid as a single object that lists all of its empty
cells gives every training output, by keeping the holes that have another hole
half a grid below them, but that list is the whole grid once more, and the rule
states no relation between objects. The objects are therefore the two figures,
the upper one first, each with all the cells of its color, whether or not they
touch, and nothing finer is needed. The class takes no `kind`. It takes `x`,
`y`, `width`, `height`, `orientation`, and `volume`, then `holes` as its only
descriptive property: the `[column, row]` places of the cells that a figure
leaves empty in its half of the grid, in reading order. It takes no color,
panel, or canvas size. `dataset.fafffa47.json` and `dataset.f2829549.json` count
such places from the corner of a figure's panel. Here they are counted from the
corner of the grid, as `x` and `y` are, as in
`o4d3d477ccd2b is Object(x=0, y=4, width=4, height=4, orientation=0, volume=12, holes=[[3, 4], [0, 5], [1, 6], [0, 7]])`
for the lower figure of the fourth training pair. An implementation therefore
describes a figure where it stands, and how the halves meet is left to the
rules.

The rules decide the kind from the volume and the holes, in the one statement
that the paragraphs on kinds above show. `l9100` is a single shape, as in the
same two datasets. One case, `if $Object.kind is l9100:`, turns each figure into
the empty space that both share. Its first statement,
`$Object.holes is $Object.holes@first.map(hole => [hole[0], hole[1] % (canvas_height / 2)])`,
lays the lower half over the upper one: the holes of the lower figure move up by
half of the grid's rows, and those of the upper figure stay. Holes of the lower
figure that are counted from the corner of its own half stay as well, so they
give the same output. The second statement introduces `points` as
`$Object.holes.filter(hole => all figure in Object: figure.holes.includes(hole))`,
the holes that every figure has, as the other two datasets do. It needs no
filter on the kind, because the validation rule refuses an object that is no
figure. The case then introduces `fill_color` as 2, and sets `x`, `y`, `width`,
and `height` to the bounding box of `points` and `volume` to their number. It
tells neither figure from the other, because both play the same part: their
output states differ only in `id` and `holes`, and they share one output mask. A
last case, `if $Object.kind is not l9100:` with the body `$Object.volume is 0`,
leaves any other object no cell, so it is not drawn. It does not ask for
`is unknown` because an implementation that leaves out the holes or the volume
gives the kind `null`. No pair holds such an object. The rules create three
properties, `kind`, `points`, and `fill_color`, leave only `orientation`
unchanged, and give the same states in every order of the rules and of the
figures, with the rules declared before or after them. Native snapshots start
with the pair's `canvas_width` and `canvas_height`, and output snapshots are
captured with all of the same pair's implementations together, followed by
`Object[:]`. Input masks retain each pair's full-size input canvas and output
masks the complete output, each padded with `0` outside the figure or the shared
space; merging them reproduces each pair's input and output. The box of the
upper figure of the first training pair is 3 by 4, rows by columns, at `y` 1,
and that of every other figure is its whole half, 4 by 4. The shared spaces have
4, 4, 2, and 1 cells in the training pairs and 4 in the test pair.
`output_canvas` is `FIT`, because each output is one half of the input canvas
that `EXACT` keeps. `FIT` crops the composed canvas to the shared space, though,
which reaches all four edges of the half only in the test pair, so neither mode
frames the training outputs, as in `dataset.0520fde7.json`. Orientation is 0 in
both states, because every figure is a pattern, neither a line, a corner, nor a
chevron. The upper figure of the fourth training pair does have a full top row
and a full left column, but also four cells beside them. No rule derives a
direction for the shared space, although the shape convention would read its two
cells in the third training pair as a line that falls to the right, 135. The
objects, the deciding properties, the rules, and the canvas mode were fixed from
the training pairs before the test pair was read, and the same rules annotate
it. The kinds are bare words and the class has no default, so the message of the
validation rule is the dataset's only quote.

The validation rule `if $Object.kind is not l9100 and canvas_height % 2 is 0:`
follows the rule that decides the kind and requires every object to fill one
half of the grid together with its holes. It triggers
`throw 'Object {{$Object.id}} must fill one half of the canvas together with its holes'`.
Without it, an object that is no figure would not be drawn, but its holes would
still be compared with those of the others. The last condition asks for an even
number of rows, because only such a grid has two halves. It spares the solver's
synthesized copies: those of all four training pairs stand on a canvas of 5
columns by 9 rows, so every copy stays `unknown` and none is drawn. On a canvas
with a tenth row, the rule would refuse them. Offline, the rules were run on
2,000 random divisions of the training grids into objects, 500 of each grid,
with each object described by its own cells. They refuse 1,975, and the other 25
give the right output, because each of their objects lies in one half, and a
place that every part of a figure leaves empty is a hole of the whole figure.
Without the validation rule, 1,625 would give a wrong picture. The rules were
also run on 870 descriptions of the eight training figures with something wrong:
a number, the orientation, or the holes, two numbers swapped, one property left
out, a kind named, the canvas given as the box, or a figure left out, described
twice, joined with the other, or cut into pieces. They refuse 299, of which 167
pass the solver's measuring, and 391 still give the right output, among them all
56 with a wrong orientation, which no rule reads. Another 19 draw nothing, and
the other 161 give a wrong picture, against 204 without the validation rule: 8
leave out a figure, and 153 list as many holes as they should but in wrong
places, such as a covered cell in place of a hole, the same hole twice,
`[row, column]` places, or places counted from 1. The rules hold only the number
of holes against the measured volume, so they cannot notice these. Of these 180
descriptions, `agentic` notices all but 13 on the training pairs, with its
training checks. In those 13 a covered cell stands in place of a hole, and the
shared space keeps its box and its volume. The test input has no output to
compare with, so there it would miss any hole in a wrong place.

`dataset.9565186b.json` annotates the four original training pairs from
`data\training\9565186b.json`, in order, followed by its test pair, sixteen
region instances in total (3, 4, 2, and 4 per training pair and 3 in the test
pair). Every input and output retains its original 3 by 3 canvas, colors, and
positions, and no grid has a zero cell. Each input is a mosaic of two to four
colors, and each object is one color region, all the cells of one color,
whether or not they touch, as in `dataset.d631b094.json`: 5, 1, and 3 cells of
colors 2, 1, and 8 in the first training pair; 4, 2, 1, and 2 cells of colors
1, 8, 3, and 2 in the second; 7 and 2 cells of colors 2 and 8 in the third;
and 2, 2, 3, and 2 cells of colors 3, 8, 4, and 1 in the fourth, listed in
reading order of each color's first cell. In the training pairs every color
forms one edge-connected piece except color 8 in the fourth, two single cells
in the top-right and bottom-left corners. Each output keeps the region with
the most cells in its color and turns every other region color 5, so 9 of the
13 training regions turn gray. The whole mosaic, the figure seen first in
`dataset.3c9b0459.json` and `dataset.74dd1130.json`, does not change as one:
its cells keep or lose their color by the region they belong to, which no
scalar property of a single mosaic object can state, so the objects are the
regions the mosaic is made of. The count decides, not the color or a share of
the canvas: the largest color, 8, never stays, the smallest stays only in the
second and third training pairs, and the kept region covers 5, 4, 7, and 3 of
the 9 cells, more than half only in the first and third. The training pairs
alone also fit reading each edge-connected piece as an object and keeping the
largest piece, because the only split color, the fourth pair's two single
color-8 cells, turns gray either way; the rules count each color as one region
instead, the unit in which every output changes, since all cells of a color
share one output color, a choice fixed from the training pairs before the
test pair was read. The class takes the optional `kind` first, then the
standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`,
then `color` as its only descriptive scalar, as in `dataset.9af7a82c.json`,
with no parts list, histogram, rank, output color, or canvas size, so no input
property names the kept color. The class defaults `kind` to
`default`, which names no geometry, but every implementation passes
`kind=l9100` first for its region, so no instance takes the default.
`width` and `height` are the column
and row counts of the region's bounding box, from a single cell to the
whole 3 by 3 canvas, and `volume` is the region's number of cells. They do not
replace `volume`, because a region's box does not count its cells: the fourth
training pair's two color-8 corner cells span a 3 by 3 box, yet that region
turns gray, while the 3 cells of color 4, a single row, keep their color. One
conditional class-level rule,
`if $Object.kind is l9100 and any other in Object: other.volume > $Object.volume:`
with the body `$Object.color is 5`, turns gray every region of kind `l9100` that
another region of its pair outnumbers: its first operand, the comparison `is`
of [NUC 86](../docs/nuc-0086.md), selects the regions of that kind, so no
region of another kind turns gray, and the quantifier `any` of
[NUC 62](../docs/nuc-0062.md) states the claim of `Object.some(...)` directly,
its binder ranges over the pair's whole population, and `$Object.volume` reads
the region the rule is evaluated for. The binder reads every region whatever
its kind, because a region's `volume` counts its cells whatever its kind, so a
larger region of another kind turns an `l9100` region gray as a larger `l9100`
region does. The condition reads no color, so the rule rewrites `color`
without an `@first` anchor, and it reads the kind without one, because no
rule changes `kind`; a tie for the most cells, which no pair has, would keep
every tied region's color. The rules create no property and leave `x`, `y`,
`width`, `height`, `orientation`, and the kind unchanged, since a region keeps
its cells when it turns gray, so input and output states share the same
keys, and a gray region's output state differs from its input state only
in `color`. Native snapshots start with the pair's `canvas_width` and
`canvas_height`, and output snapshots are captured with all of the same pair's
implementations together, followed by `Object[:]`, so every region is compared
with its whole pair. The kind `l9100` is a single shape, as in
`dataset.9af7a82c.json` and `dataset.d631b094.json`, in both states of every
region. A region of a kind that the rule does not name,
such as the default `default` of an implementation that leaves out `kind`, or
an invented kind, keeps its color, and the rules raise no error. Input
masks retain each pair's full-size 3 by 3 input canvas and output masks the
complete 3 by 3 output, each padded with `0` outside its region; merging them
reproduces each pair's input and output. `output_value.x` and `output_value.y`
record the region's nonzero bounding-box origin, unchanged from its input.
`output_canvas` is `EXACT` because
each output keeps its input's 3 by 3 canvas; with no zero cell to crop, `FIT`
would frame the same grids. Orientation is the direction each region points,
the same in both states because a region keeps its cells when it turns gray:
315 and 135 for the first training pair's color-2 and color-8 regions,
corners that point toward the top-left and bottom-right vertices of their
boxes; 90 for the five horizontal rows of 2 or 3 cells, lines without a head;
and 0 for the vertical lines, the single cells, the T and C shapes, and the
regions split into separate cells. The test pair follows the training pairs at
the same level and is annotated by the same rules.

The validation rule
`if not exactly 1 region in Object: region.color@first is $Object.color@first:`
requires one region per input color. Splitting a color across regions
would change the volume comparison. The rule uses input colors because
several regions may legitimately turn 5.

`dataset.995c5fa3.json` annotates the four original training pairs from
`data\training\995c5fa3.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.995c5fa3.json`, fifteen tile instances in
total, three per pair. Every input retains its original canvas of 4 rows and 14
columns, and every output its original 3 by 3 canvas, cell for cell. Each input
shows three tiles of four by four cells in color 5, side by side. A tile is
full, or it has a gap of four cells: in its middle, half on its left and half on
its right side, or at its lower edge. In the output each tile, from left to
right, becomes one row, from top to bottom, in the color of its form: 2, 8, 3,
and 4, in that order.

The training pairs settle this for the four forms. Of 78,732 ways to give each
tile a line of the output, across or down, and each form a color, only this one
gives all four outputs. They leave open what a gap elsewhere means, and whether
a row has three cells because there are three tiles. The rules give a square gap
at any other edge color 4 as well, and make every row three cells long.

Each object is one whole tile, the figure seen first, and nothing finer is
needed. But the three forms with a gap have the same box, the same volume, and
the same orientation, 0. So the class adds one count, `center_volume`, the
tile's cells that lie on no edge of its box: 0, 4, and 2 for these forms. No
row, column, half, or quarter of a tile tells the three apart by its number of
cells, and no quarter turn changes this count. The kind that the rules select
from the two counts decides only the color. All else is the same for every tile,
so no rule needs a guard:

```nuc
$Object.fill_color is {l9100: 2, l2228: 8, l4322: 4, l4196: 3}[$Object.kind]
$Object.y is count tile in Object: tile.x@first < $Object.x@first
```

The row is the number of tiles further left, a count as in
`dataset.746b3537.json`, and reads their places with `@first`, because every
tile moves to column 0. There it is three cells wide and one high, with
orientation 90, that of a horizontal line. The rules create `kind` and
`fill_color`, and give the same states in every order. They were fixed from the
training pairs before the test pair was read, and they annotate it unchanged.
`output_canvas` is `FIT`, because an output is smaller than its input.

The validation rule, `if $Object.kind is null or $Object.width@first is not 4:`,
asks for one whole tile, because the rules count the tiles. The kind alone is
not enough: the upper row of every training grid has 12 cells too. Two sorts of
pieces still pass as `l4322`: a full tile without its upper or lower row,
because the rule reads no height, and four columns across two tiles. Then the
rules refuse the rest of the grid, or `agentic` finds that no object holds it.
The message is the dataset's only quote. Offline, the rules refused all 516
divisions tried besides the four into whole tiles, and 178 of 500 wrong
descriptions. Another 208 still gave the right output, because no rule reads the
row, height, or orientation, and a column only puts the tiles in order. Of the
last 114, `agentic` notices 106, a tile described twice only in a training pair,
but not the eight with the `center_volume` of another form. Its synthesized
copies end in the training outputs, because each tile is turned in place.

`dataset.99b1bc43.json` annotates the four original training pairs from
`data\training\99b1bc43.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.99b1bc43.json`, fifteen instances in total,
three per pair. Every input retains its original 9 by 4 canvas, 9 rows of 4
columns, and every output its original 4 by 4 canvas, with their colors,
positions, and zero cells. The grids are laid out like those of
`dataset.6430c8c4.json`: each input shows two 4 by 4 panels, one above the
other, with a color-4 wall between them, the canvas's middle row. The upper
panel holds a color-1 figure and the lower one a color-2 figure. Each output is
one panel: it lays the lower panel over the upper one and paints color 3 every
cell that exactly one of the two figures covers, while every other cell is 0.
The training pairs settle this. Of 1,024 explanations, each panel turned or
mirrored in any of 8 ways, combined with each of the 16 ways to paint a cell by
which of the two figures cover it, only this one gives all four outputs, and no
other gives more than one. Sliding one whole figure over the other and merging
the masks, the big picture of this change, falls short: merging only adds cells,
so it gives every cell that either figure covers and never tells which ones both
cover. Each object therefore also lists its own cells, as in
`dataset.0520fde7.json`, while it stays a whole figure. The objects are the
upper figure, the wall, and the lower figure, listed from top to bottom, each
figure with all the cells of its panel, whether or not they touch. Nothing finer
is needed: single cells as objects give the same outputs, but take 18 to 26
objects per training pair where three are enough. The whole grid as one object
gives them too, but only as a list of cells that names neither figure.

The class takes no `kind`. It takes `x`, `y`, `width`, `height`, `orientation`,
and `volume`, then `points` as its only descriptive property: the
`[column, row]` places of the object's cells, in reading order, counted from the
corner of the grid like `x` and `y`. In the first training pair, the lower
figure is
`o737f8570126f is Object(x=0, y=5, width=4, height=4, orientation=0, volume=8, points=[[1, 5], [3, 5], [3, 6], [0, 7], [3, 7], [0, 8], [1, 8], [2, 8]])`.
`dataset.6430c8c4.json` lists the holes of its figures instead, because its
outputs show the cells that both leave empty. Holes would give the right outputs
here as well, but a hole that only one figure has is a cell of the other one, so
each figure would draw the other's cells. The rules decide the kind from the
place and the height, in the statement that the paragraphs on kinds above show.
The transformation is one `if $Object.kind is l9100:` with an `else`. Its first
statement,
`$Object.points is $Object.points@first.map(point => [point[0], point[1] % ((canvas_height + 1) / 2)])`,
slides the lower panel up over the upper one, by a panel and the wall. The
second introduces `unshared` as
`those point in $Object.points: exactly 1 figure in Object: point in figure.points`,
the cells that a figure shares with no other: the counting quantifier of
[NUC 176](../docs/nuc-0176.md) asks for exactly one object on the place, which
can only be the figure itself. It needs no guard for the wall, whose cells stay
in the middle row, below the panel that the figures now share. The case then
introduces `fill_color` as 3 and gives each figure the bounding box and the
number of its unshared cells, with the box spelled as in
`dataset.6430c8c4.json`. So each figure draws only what is its own, and no cell
is drawn twice. A figure that lies wholly inside the other keeps no cell and is
not drawn, although no pair shows one. The `else` holds `$Object.volume is 0`,
so neither the wall nor an `unknown` object is drawn.

The rules create three properties, `kind`, `unshared`, and `fill_color`, leave
only `orientation` unchanged, and give the same states in every order of the
rules and of the objects, with the rules declared before or after them. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with all of the same pair's implementations together,
followed by `Object[:]`, because each figure reads the cells of the other. Input
masks retain each pair's full-size input canvas and output masks the complete
output, each padded with `0` outside its object. The wall's output mask is
empty, and merging the masks reproduces each pair's input and output. The upper
and the lower figure keep 2 and 4, 1 and 5, 6 and 2, and 2 and 7 cells in the
training pairs, and 6 and 4 in the test pair. `output_canvas` is `FIT`, because
each output is one panel, smaller than the input canvas that `EXACT` keeps. The
kept cells reach all four edges of the panel in every pair but the first, whose
output has two empty rows on top, so neither mode frames that one, as in
`dataset.0520fde7.json`. Orientation is 90 for the wall, a horizontal line
without a head, and 0 for every figure, a pattern that is neither a line, a
corner, nor a chevron. No rule derives a direction for the cells that a figure
keeps, although the shape convention would read the two of the upper figure in
the first training pair as a line that falls to the right, 135. The objects, the
deciding properties, the rules, and the canvas mode were fixed from the training
pairs before the test pair was read, and the same rules annotate it. The kinds
are bare words and the class has no default, so the message of the validation
rule is the dataset's only quote.

The validation rule
`if $Object.points@first.length is not $Object.volume@first:` follows the rule
that decides the kind and triggers
`throw 'Object {{$Object.id}} must have one point per input cell'`. It is that
of `dataset.0520fde7.json`, with `points` read at `@first` as well, because a
rule moves them. The solver measures the volume but not the list, and a point
too few or too many usually changes the output. No rule refuses an object that
reaches across the wall, such as both figures described as one: it stays
`unknown` and is not drawn. The wall's own synthesized copy can be such an
object, because the solver moves each object a cell right and down and turns it
by a quarter. The copies of the third training pair stand on 11 rows, where the
turned wall crosses the middle one and only the two figures are drawn. Those of
the other training pairs stand on 10 rows, which have no middle one. There all
three count as figures, and the lower one lands between two rows, so the solver
leaves it out and validates the other two. No copy raises an error. Offline, the
rules were run on 544 divisions of the training grids into objects, 500 of them
random and the others plain ones, such as the rows, the columns, the pieces that
touch, or the single cells, with each object described by its own cells. They
give the right output for the 276 in which no object reaches across the wall. A
figure may be cut in any way, because a place counts once for each panel that
covers it. For the other 268, they draw nothing in 151 and a wrong picture in
117. A rule that refused such an object only beside a wall, as that of
`dataset.d23f8c26.json` does beside a middle column, would spare the copies but
catch only 33 of the 268. The rules were also run on 498 descriptions of the
twelve training objects with one thing wrong, up to 24 of each of 35 sorts,
drawn at random: a number, the orientation, or the points, two numbers swapped,
one property left out, a kind named, the canvas given as the box, or an object
left out, described twice, cut into its pieces, or joined with another. They
refuse 137, of which 102 pass the solver's measuring, and 215 still give the
right output. Another 4, which join the two figures, draw nothing. The other 142
give a wrong picture, against 215 without the validation rule. `agentic` refuses
29 of them by measuring the cells, and its training checks notice all but 11 of
the rest. In those 11, a point in a wrong place leaves every box and every
volume as it was. The test input has no output to compare with, so there it
would miss any point in a wrong place, and a figure whose height is left out.

`dataset.99fa7670.json` annotates the four original training pairs from
`data\training\99fa7670.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.99fa7670.json`, eleven point instances in
total, 2, 1, 2, and 3 in the training pairs and 3 in the test pair. Every input
and output retains its original canvas, 6 by 6, 3 by 3, 6 by 6, 7 by 5, and 7 by
8, rows by columns, cell for cell. Each input shows a few single cells, each in
a row and a color of its own. In the output each one has grown into a hook. It
runs right to the edge of the grid and then down along that edge, as far as the
row before the next cell's, or the last row.

The training pairs settle this. Of 15,360 ways to draw two arms from every
point, four give all four outputs. Two of them are this one, with the hooks
drawn in either order. In the other two an upper hook runs on, and a lower one
covers what is too much. That gives the same picture only while the points are
drawn from top to bottom, and the states would count covered cells.

Each object is one of the points, the figures seen first, and grows into a whole
hook, so nothing finer is needed. The whole grid falls short as an object,
because its box and volume do not say where its points lie. The class, the
`else`, and the output canvas, `EXACT`, are as in `dataset.46442a0e.json`. One
`if $Object.kind is l7544:` gives every hook its box:

```nuc
$Object.width is canvas_width - $Object.x
$Object.height is min of Object.map(point => point.y).concat(canvas_height).filter(row => row > $Object.y) - $Object.y
```

The second statement relates each point to the others. It takes the rows of all
points, adds the end of the grid as one more row, and measures to the nearest of
them below the point's own. So the last point needs no case of its own, and the
order in which the points are listed changes nothing. `volume` is the width plus
the height less one, because the two arms share a cell. `orientation` becomes
45, because a hook is a corner that points to the top right. `x` and `y` stay,
and the rules create only `kind`. The rules were fixed from the training pairs
before the test pair was read, and they annotate it unchanged.

The dataset has no validation rule. Two points in one row, which no pair shows,
would each still get a whole hook, and the later one would cover cells of the
other. Offline, 218 of 417 descriptions of the training points with one thing
wrong still give the right output, 16 draw nothing, and 183 draw a wrong
picture. On an unseen input `agentic` refuses those of the last two sorts, all
but the eight that leave out a point's volume, which leaves it undrawn. A rule
that asked for a row of its own for each point would refuse 28 of the 417: 20
with a wrong row, which measuring finds as well, and the 8 that describe a point
twice, which draw the right output. The six other ways to divide the training
points into objects join some of them. What they join is not drawn, and
`agentic` notices none of the six. The solver's synthesized copies of the points
only move, because a single cell turns in place, and the rules give each one a
hook that fits its grid.

`dataset.9af7a82c.json` annotates the four original training pairs from
`data\training\9af7a82c.json`, followed by its test pair, nineteen region
instances in total (3, 4, 4, 3, and 5 per pair). The fully colored input
canvases retain their original sizes: 3 by 3, 3 by 4, 4 by 3, 4 by 3, and
4 by 4, rows by columns. Each color is one region,
with its original cells and position. Cell counts range from 1 to 6 and are
distinct within each pair. Each output is a histogram: the region
with the r-th largest cell count becomes a vertical bar of its color in
column r, starting at the top row and as tall as the region's cell count,
giving the original 5 by 3, 6 by 4, 5 by 4, 6 by 3, and 6 by 5 outputs. The
class takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, and `volume`, where `width` and `height` are
the column and row counts of the
region's bounding box, 1 to 4 each, and `volume` the region's number of cells,
followed by `color` as a scalar. The class defaults `kind` to `default`,
which names no geometry, but every implementation passes `kind=l9100` first
for its region, so no instance takes the default.
The first class-level conditional, the validation rule
`if not exactly 1 region in Object: region.volume is $Object.volume:`,
requires each region to have a distinct volume. Two regions of equal volume
would have the same number of taller bars and claim the same output column.
The second, `if $Object.kind is l9100:`, selects every region of
kind `l9100`, a single shape, and the five rules of its
body resize each of them into its bar:
`width` becomes 1 and `height` the cell count, as `$Object.height is $Object.volume`
sets it, `y` moves to the output origin 0, and `x`,
the bar's column, comes from the pair's population:
`Object.filter(other => other.kind is l9100 and other.height > $Object.height).length`
counts the taller bars, those of the larger regions, and re-evaluates
whenever an instance is added. The filter counts only objects of kind
`l9100`, because a region of another kind turns into no bar and keeps its
input `height`, its box's row count rather than its cell count, so counting
it could push a bar into a column that no bar fills. The condition and the
filter read the live kind, which never changes, because no rule assigns
`kind`, so each region keeps its input kind in its output.
The five rules share one conditional because separate `if` rules with the same
condition text replace each other, as the
[language reference](../docs/README.md#conditionals) states, so a conditional
per rule would keep only the last rule. The bar's size is the object's own
`width` and `height`, so the rules create no property, and input and output
states share the same keys. Each pair lists its instances largest first.
Native output snapshots are captured with all of the same pair's
implementations together, followed by `Object[:]`, so every recorded `x` counts
all larger regions of its pair.
A region of a kind that the second conditional does not name, such as
the default `default` of an implementation that leaves out `kind`, or an
invented kind, keeps its input state. Its volume must still differ from
every other region's volume.
Kinds identify the geometry: `l9100` is a single shape, as in
`dataset.28bf18c6.json`, which each region keeps as its bar's kind. Input
masks retain each pair's full-size, zero-padded input canvas; output masks
retain each pair's full-size output canvas padded with `0` outside the bar.
`output_value.x` and `output_value.y` record the bar's nonzero bounding-box
origin, not offsets to apply again, and
`output_value.width`/`output_value.height` equal that bounding box's size.
`output_canvas` is `FIT` because each histogram fills its nonzero bounding box,
and two outputs are wider than their inputs. Each state's orientation follows
its own shape. Seven
input regions are corners, a full edge row and a full edge column of their
box, which point toward the box corner where the two meet: 45 at the top
right, 135 at the bottom right, 225 at the bottom left, and 315 at the top
left. Three regions are horizontal bars of two or three cells, at 90; the
two vertical bars and the four single cells are at 0, and so are the three
remaining regions, a notched block and two zigzags, which have no
direction. Every
output state is a vertical bar, at 0 by its vertical axis, or a single cell,
also 0, so the rule `$Object.orientation is 0` in the conditional's body stands
every bar upright, whatever its region's orientation. The test pair follows
the training pairs at the same level and is annotated by the same rules.

`dataset.9dfd6313.json` annotates the three original training pairs from
`data\training\9dfd6313.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.9dfd6313.json`, fourteen instances in total,
2, 3, and 4 in the training pairs and 5 in the test pair. Every input and output
retains its original canvas, colors, positions, and zero cells: 3 by 3, 4 by 4,
and 5 by 5 in the training pairs and 6 by 6 in the test pair. Each input shows a
gray line of color 5 along the whole main diagonal, from the top-left to the
bottom-right corner, and one to four small figures of one color each below it.
Each output is the same picture mirrored over the line, so the cell in row r and
column c moves to row c and column r: the line stays, and every figure changes
sides. This mirror is the only one of the square's eight turns and mirrors that
reproduces any of the training outputs. The whole picture, seen first, is what
is mirrored, as in `dataset.74dd1130.json`. As a single object it would keep its
position, its box, its orientation, and its volume, and the mirror could only be
a note for whoever draws it, which the solver does not measure. Nor does the
picture change as one, since its line stays. The objects are therefore the line
and the figures beside it, each a whole group of touching cells of one color,
listed in reading order with the line first. The figures are a cell of color 3
in the first training pair; a vertical bar of color 6 and a cell of color 4 in
the second; a horizontal bar of color 8, a vertical bar of color 2, and a cell
of color 1 in the third; and a horizontal bar of color 3, a vertical bar of
color 2, a horizontal bar of color 8, and a cell of color 6 in the test pair.
Every bar has two cells. The class takes no `kind`: it takes `x`, `y`, `width`,
`height`, `orientation`, and `volume`, then `color` as its only descriptive
scalar, with no mirror axis, cell list, or canvas size, as in
`oa9395a64d5b1 is Object(x=0, y=2, width=1, height=2, orientation=0, volume=2, color=6)`
for the bar of the second training pair. The rules decide the kind from the
volume and the box, in the one statement that the paragraphs on kinds above
show: `l9100`, a single shape as in `dataset.28bf18c6.json`, is a figure, and
`l8001`, a line as in `dataset.line.json`, is the gray line, here a diagonal one
without a head. The color would tell the two apart as well, because only the
line is gray, but it would not say that a figure fills its box, which the
transformation needs. One case, `if $Object.kind is l9100:`, mirrors a figure.
`$Object.x is $Object.y@first` and `$Object.y is $Object.x@first` swap the
column and the row where its box starts, as a mirror over the main diagonal
does, and `$Object.orientation is ($Object.orientation@first + 90) % 180` gives
it a quarter turn. A mirror is not a turn, but the mirror image of a box that
one color fills is also its quarter turn, so here the orientation states what
takes a `mirror_axis` in `dataset.74dd1130.json`. `width` and `height` stay
those of the figure's own box, as in `dataset.ed36ccf7.json`, and the turned box
is `height` columns wide and `width` rows tall: the vertical bar of the second
training pair keeps `width` 1 and `height` 2, and its output mask covers two
columns of the top row. The line needs no case, because the mirror maps it onto
itself. A last case,
`if $Object.kind is not l9100 and $Object.kind is not l8001:` with the body
`$Object.volume is 0`, leaves any other object no cell, so it is not drawn. It
does not ask for `is unknown` because an implementation that leaves out the
volume, the width, or the height gives the kind `null`. No pair holds such an
object. No rule reads `color`. It says that an object has one color, which the
solver measures, and only then is a figure's quarter turn its mirror image: a
bar of two colors would come out with its ends exchanged. Each figure is
mirrored on its own, so no population operation appears. Read from the place of
the line object, the mirror gives the same states, because on the main diagonal
the line's column and row cancel out, but it needs exactly one line in the grid.
The rules create one property, `kind`, and leave `width`, `height`, `volume`,
and `color` unchanged. They give the same states in every order of the rules and
of the instances, with the rules declared before or after them. Native snapshots
start with the pair's `canvas_width` and `canvas_height`, and output snapshots
are captured with all of the same pair's implementations together, followed by
`Object[:]`. Input masks retain each pair's full-size input canvas and output
masks the complete output, each padded with `0` outside its object; merging them
reproduces each pair's input and output. `output_canvas` is `EXACT` because each
output keeps its input's canvas; the line reaches all four edges, so `FIT` would
frame the same grids. Orientation is 135 in both states for the line, which
falls to the right. A vertical bar goes from 0 to 90 and a horizontal one from
90 to 0, and the sum is taken modulo 180 because a bar without a head has an
axis and no direction. A single cell starts at 0 and takes the same turn, to 90,
as the patterns of `dataset.ed36ccf7.json` take theirs, although it looks the
same afterwards. The objects, the deciding properties, the rules, and the canvas
mode were fixed from the training pairs before the test pair was read, and the
same rules annotate it. The kinds are bare words and the class has no default,
so the message of the validation rule is the dataset's only quote.

The validation rule
`if $Object.kind is l8001 and $Object.x@first is not $Object.y@first:` follows
the rule that decides the kind and requires the line to start in the same column
as row. Swapping the two mirrors a figure over the main diagonal, which is the
gray line only where the line lies on it. A line beside it triggers
`throw 'Line {{$Object.id}} must lie on the main diagonal of the canvas'`. The
rule opens with the kind because a figure may lie anywhere. It does not ask
whether the line falls or rises, because the solver's synthesized copies are
turned a quarter turn, after which it rises. Offline, the rules were run on 496
descriptions of the nine training objects with one thing wrong: a number, the
orientation, or the color, two properties swapped, one left out, a kind named,
or the object itself left out or described twice. They refuse 39 and leave 159
undrawn, among them every wrong volume, width, and height but the six that give
the line the box of a bar. Another 105 still give the right output, all 63 with
a wrong orientation among them, because a figure takes its quarter turn from any
orientation and the line keeps its own. The other 193 do not: 82 put the object
in a wrong place or turn it wrongly, 90 name another color or none, 12 leave a
figure without a place, and 9 leave the object out. No rule can notice these.
`agentic` can, because it compares the numbers and the color with the object's
cells and looks for cells that no object covers. Only a left-out color, which
the cells still show, and a left-out `x` or `y` pass its training checks, and it
refuses the missing place on the test input. The rules were also run on all
1,165 sets of cells that the training pictures hold, each described by its own
numbers. Of the 65 sets of one color none gives a wrong output: 43 are drawn
right, among them every single cell of the line and of the bars, and 22 are not
drawn. Of the 1,100 sets of several colors, 970 are not drawn, the three whole
pictures among them, 22 are refused, and 108 are drawn wrong, because their
cells fill their box or number as many as its rows and its columns. `agentic`
refuses all 1,100, since a set has more than the one color it names.

`dataset.a3df8b1e.json` annotates the three original training pairs from
`data\training\a3df8b1e.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.a3df8b1e.json`, four point instances in total,
one per pair. Every input and output retains its original canvas of 10 rows and
2, 3, 4, and 5 columns, cell for cell. Each input shows a single cell in the
lower left corner. In the output a line climbs from it to the top of the grid,
one row up and one column across at a time, and turns back at each side edge,
like a ball between two walls.

The training pairs settle this. Of 42,336 ways for the point to climb, eight
give all three outputs, all with this line. They differ in what no pair shows:
whether it ends at the top edge or after ten rows, whether it takes the point's
color or always color 1, and which way a point in an inner column would start.
The rules climb to the top edge in the point's color, and to the right first.

Each object is that point, the only figure in the input, and it grows into the
whole line, so nothing finer is needed. But a box and a volume do not say where
a line turns: 931,502 figures with one cell in each row share those of the third
output. So the rules also list the line's columns. The class, the masks, and the
snapshots are as in `dataset.46442a0e.json`. One `if $Object.kind is l7544:`
gives the line its course and then its box:

```nuc
$Object.round_trip is (0..<canvas_width).concat((1..<canvas_width - 1).reverse())
$Object.columns is (0..=$Object.y@first).map(row => $Object.round_trip[($Object.x@first + $Object.y@first - row) % $Object.round_trip.length])
$Object.x is min of $Object.columns
$Object.y is 0
$Object.width is $Object.columns.distinct().length
$Object.height is $Object.columns.length
$Object.volume is $Object.height
```

The first statement lists the columns of one trip across the grid and back,
`[0, 1, 2, 3, 2, 1]` in the third training pair. The second gives each row, from
the top edge down to the point, its column on that trip, which starts over as
often as the rows need. The box follows from the list, so it also fits a line
that ends before it reaches the other side. Each statement has to come after
those it reads. `orientation` stays 0, because a zigzag points nowhere. A last
case, `if $Object.kind is unknown:`, leaves any other object no cell.
`output_canvas` is `EXACT`. The rules create `kind`, `round_trip`, and
`columns`. They were fixed from the training pairs before the test pair was
read, and they annotate it unchanged.

The dataset has no validation rule, because a point gets its line wherever it
lies. Offline, `agentic` refused 243 of 282 descriptions of the training points
with one thing wrong, and the other 39 still gave the right output. It refuses
the three that leave out the volume only when their line is drawn. With an
`else` instead of the last case they would pass and draw nothing. A single cell
leaves no other way to divide a grid into objects. The solver's synthesized
copies lie in the second column of a grid of 11 rows, and each line starts at
its copy. Of a line that no learned pair shows, `agentic` measures only the box
and the volume, so it did not notice one drawn upside down or mirrored. That is
why the columns are listed from the top, in the order in which a grid is
written.

`dataset.a416b8f3.json` annotates the three original training pairs from
`data\training\a416b8f3.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.a416b8f3.json`, four picture instances in
total, one per pair. Every input and output retains its original canvas, colors,
positions, and zero cells: 3 by 3, 4 by 3, and 4 by 4, rows by columns, in the
training inputs and 5 by 4 in the test input, and as many rows but twice as many
columns in each output. Each input shows one picture of two to five colors with
empty cells around it, and each output shows the whole grid twice, side by side.
Each object is that whole picture, every nonzero cell of its grid, the figure
seen first, and since the grid is repeated as one, no finer object is needed.
Either half of an output could be the grid as it is, its left-right or
top-bottom mirror image, or its half turn. Of these 16 ways to set two grids
side by side, only this one reproduces any training output. The grid is repeated
and not the box of its picture, because the empty bottom row of the first
training pair returns in its output. The pairs leave open whether the second
picture stands the grid's width or the picture's own width further to the right,
because every picture is as wide as its grid. The rules take the grid's width,
which repeats a picture beside an empty column together with that column. The
class takes no `kind`. It takes only the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, with no color, parts list, or canvas
size, because the picture's cells travel in its masks, as in
`occ9694c27f26 is Object(x=0, y=0, width=3, height=2, orientation=0, volume=4)`
for the first training input. The rules decide the kind from the column in which
the picture ends, in the one statement that the paragraphs on kinds above show:
`l9100` is a single shape, as in `dataset.28bf18c6.json`, whose outputs also
show a shape twice. One case, `if $Object.kind is l9100:`, turns the picture
into the figure that the two pictures form. `$Object.repeat_count is 2` gives
their number, under the name that `dataset.28bf18c6.json` uses.
`$Object.width is $Object.width@first + canvas_width` makes the figure one
canvas width wider than the picture, because the second picture stands that far
to the right of the first, and
`$Object.volume is $Object.volume@first * $Object.repeat_count` counts the cells
of both. The count has to be stated: without it, the output state could also be
that of a picture beside its mirror image, as in `dataset.6d0aefbc.json`. A
direction does not, because the two pictures are alike and form the same figure
whichever of them was there first. A last case, `if $Object.kind is not l9100:`
with the body `$Object.volume is 0`, leaves any other object no cell, so it is
not drawn. It does not ask for `is unknown` because an implementation that
leaves out `x` or the width gives the kind `null`. No pair holds such an object.
Each object is repeated on its own, so no population operation appears. The
rules create two properties, `kind` and `repeat_count`, and leave `x`, `y`,
`height`, and `orientation` unchanged. Native snapshots start with the pair's
`canvas_width` and `canvas_height`, and output snapshots are captured with the
pair's implementation followed by `Object[:]`. Input masks retain each pair's
full input canvas and output masks the complete output; with one object per
grid, each mask equals its pair's grid, and merging them reproduces each pair's
input and output. `output_canvas` is `EXACT`: the composed canvas starts at the
input's dimensions and grows right to hold the figure, as in
`dataset.6d0aefbc.json`. `FIT` would crop the empty bottom row of the first
training output. Orientation is 0 in both states, because a picture is neither a
line, a corner, nor a chevron and is not turned. The objects, the deciding
properties, the rules, and the canvas mode were fixed from the training pairs
before the test pair was read, and the same rules annotate it. The kinds are
bare words, and with neither a class default nor an error message the code holds
no quote.

The dataset has no validation rule, because its rules assume nothing that a
correctly measured object can break. Each object is repeated in its own place,
so it does not matter how a grid is divided into objects. Offline, all 892 ways
to divide the first two training pictures and 500 random ways to divide the
third gave the right output. So did the three pictures when they were turned and
set on wider canvases, 216 grids in all, 192 of them with an empty column beside
the picture. The rules were also run on 142 descriptions of the three pictures
with something wrong: a number or the orientation, the width and the height
swapped, one property left out, a kind named, the canvas given as the box, or
the picture left out, described twice, or cut into its colors, one-color pieces,
rows, columns, halves, or cells. They refuse none, because no rule throws. Of
the 142, 54 still give the right output: all 24 with a wrong or missing
orientation, which no rule reads, all 21 cuts, the 6 that name a kind, and the 3
that describe the picture twice. Another 20 draw nothing, among them all 10 with
a wrong or missing `x`. The other 68 give the picture a wrong size, a wrong row,
or no size or place at all. `agentic` refuses 59 of these by measuring the
picture's cells. The last 9 leave out the height, the volume, or `y`: the first
two change no drawing, and it refuses the missing `y` on the test input.

`dataset.a5f85a15.json` annotates the three original training pairs from
`data\training\a5f85a15.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.a5f85a15.json`, eight line instances in total,
1, 2, and 2 in the training pairs and 3 in the test pair. Every input and output
retains its original canvas of 3, 8, 6, and 12 rows and as many columns, cell
for cell. Each input shows one to three diagonal lines of one color that fall to
the right from edge to edge. In the output every second cell of each line has
turned to color 4, counted from its upper end and starting with the second one.

What the training pairs leave open is where the count starts. Of 35 properties
of a cell, four decide alone, odd or even, which of the 20 training cells
change: its place in its line, counted from the upper end; the smaller of its
column and its row, the same number for a line from an edge; its column; and its
place in a count that runs on into the second line. The rules count each line by
itself, which says something about the line wherever it lies. Counted by the
columns of the grid, the same line one column farther right would change its
other cells.

Each object is one line, the figure seen first, so nothing finer is needed. The
class, the masks, the snapshots, and the output canvas, `EXACT`, are as in
`dataset.46442a0e.json`. One `if $Object.kind is l8001:` names what changes, as
in `dataset.d406998b.json`, but by rows:

```nuc
$Object.recolored_rows is ($Object.y..<$Object.y + $Object.height)[1::2]
$Object.new_color is 4
```

The slice takes every second row of the line from its second one on, `[1, 3, 5]`
and `[5, 7]` in the second training pair, counted from the top edge of the grid,
as `y` is. A line has one cell in each of its rows, so in any other row it keeps
its color. The box, the volume, and `orientation`, 135, stay the same. The rules
create `kind`, `recolored_rows`, and `new_color`, and give the same states in
every order. They were fixed from the training pairs before the test pair was
read, and they annotate it unchanged.

The validation rule refuses an object without the numbers of a diagonal line,
and a line that goes on in another object, where its count would start anew. Its
message is the dataset's only quote. Offline, it refused 500 of 507 divisions of
the training grids into objects. Of the other seven, four gave the right output,
the whole lines of each pair among them, and in three, scattered cells have the
numbers of one line. Of 465 descriptions with one thing wrong the rules refused
223, 79 still gave the right output, and `agentic` notices the other 163 on any
input. The solver's synthesized copies rise to the right, as no line of the
pairs does. The rows count from the upper end there too, so each copy changes
the same cells as its source. Counted by its own columns, from the left, a line
with an even number of cells would not.

`dataset.a65b410d.json` annotates the three original training pairs from
`data\training\a65b410d.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.a65b410d.json`, four bar instances in total,
one per pair. Every input and output retains its original canvas of 7 by 7, 8 by
9, 7 by 9, and 9 by 9, rows by columns, cell for cell. Each input shows one bar
of color 2 at the left edge. In the output it has grown into a staircase in the
upper left corner: the bar keeps its place and its color, every row above it
holds a bar of color 3, one cell longer than the one below it, up to the top
edge, and every row below it a bar of color 1, one cell shorter than the one
above it, down to a single cell.

The training pairs settle this for a bar like theirs. Of 2,704,000 ways to draw
the rows, 1,440 give all three outputs, and they differ only in what no training
pair shows: more than three rows above or below the bar, a row that would pass
the right edge, and a bar of another color. Nor does any pair show a bar away
from the left edge, an upright one, or two bars in one grid. The rules go on to
the edges of the grid and end a row there, because every output has the size of
its input, and they fix the three colors.

Each object is the whole bar, the only figure in the input, so nothing finer is
needed. The staircase is a triangle with two equal legs, each as long as the bar
plus one cell for every row above it. But 3,086 figures whose rows all begin at
the left edge of the box share the box and the volume of the second output. So
the rules list the rows from the top edge down, each with its width, counted
from `x`, and its color, and the box and the volume follow from the list, as in
`dataset.db3e9e38.json`:

```nuc
$Object.rows is (0..<canvas_height).map(y => ({width: min of [$Object.width@first + $Object.y@first - y, canvas_width - $Object.x], color: 3 if y < $Object.y@first else 2 if y is $Object.y@first else 1})).filter(row => row.width > 0)
```

The list starts in the top row of the grid, so a row's place in it says where
the row lies. The range of the grid's rows ends the staircase at the lower edge,
`min of` ends a row at the right edge, and the filter leaves out rows without a
cell. The class, the kind rule, the last case, and the reason for stating
`orientation` are those of `dataset.bbc9ae5d.json`. The rules create `kind` and
`rows`, and give the same states in every order. They were fixed from the
training pairs before the test pair was read, and they annotate it unchanged.
`output_canvas` is `EXACT`.

The validation rule, `if Object.length > 1:`, asks for the bar as the only
object on its canvas, because the staircase grows from the whole bar's length,
and a second one could cover its cells. Its message is the dataset's only quote.
It refuses 19 of the 22 ways to divide the training bars into objects, all but
the three whole bars; without it, 18 gave a wrong picture. Offline, of 473
descriptions with one thing wrong, the rules refused 3, 45 still gave the right
output, 330 drew nothing, 18 could not be drawn, and 77 gave a wrong output. Of
these last 425, `agentic` notices 413 on any input, 9 without the width, the
height, or the volume only in a training pair, and 3 without `y` never. The
solver's synthesized copies stand the bar upright. No pair shows what would grow
from such a bar, so they stay `unknown` and are not drawn.

`dataset.a740d043.json` annotates the three original training pairs from
`data\training\a740d043.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.a740d043.json`, eight instances in total, a
ground and a picture per pair. The inputs retain their original canvases of 5 by
7, 7 by 7, 7 by 6, and 6 by 6, rows by columns, and the outputs theirs of 3 by
3, 2 by 3, 3 by 2, and 2 by 2, cell for cell. No input has an empty cell: a
ground of 29, 45, 36, and 33 cells in color 1 covers all that the picture on it
leaves free, which has 6, 4, 6, and 3 cells in two other colors. Each output is
the picture alone, cut out to its box and empty where the ground showed through.

The whole grid as one object would fall short, because one part of it goes and
the other stays. Nothing finer than these two is needed: the two bars of the
second training pair keep the column between them, so even a picture whose cells
do not touch moves as one. Of 80 readings of the training pairs that were tried,
the six that fit all three differ only in how they find the ground.

The class takes only the six standard properties, as in
`o0721a5c4d128 is Object(x=1, y=1, width=3, height=3, orientation=0, volume=6)`
for the first picture. The paragraphs on kinds above show how the rules tell the
two objects apart. The case for `l9100` then moves the picture to the output's
origin, and
`$Object.volume is $Object.volume@first if $Object.kind is l9100 else 0` leaves
the ground no cell, as one conditional value for the reason that the paragraph
on `dataset.7b7f7511.json` gives. The rules create one property, `kind`. Masks
and snapshots are made as in `dataset.f76d97a5.json`, so the ground's output
mask is empty.

The validation rule, `if Object.length > 2:`, asks for one ground and one
picture, because two pictures would both move to the output's origin and cover
each other. It lets a single object pass, because the rules run as each one is
added. Offline, they refuse all 394 divisions of the training grids into more
than two objects that were tried; of the 149 other divisions into one or two, 31
draw nothing and 118 a wrong picture. Of 463 wrong descriptions they refuse 29,
and 252 still give the right output, among them all with a wrong `x`, `y`, or
orientation. `agentic` notices 107 of the others by measuring the cells. The
last 75 give a cell to the wrong object, leave a property out, or join the
figures.

`output_canvas` is `FIT`, because the picture's box is the whole output.
Orientation is 0 in both states, except for the test pair's picture, a corner
that points to the bottom right, at 135. The rules were fixed from the training
pairs before the test pair was read, and they annotate it unchanged. The message
of the validation rule is the dataset's only quote.

`dataset.a79310a0.json` annotates the three original training pairs from
`data\training\a79310a0.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.a79310a0.json`, four figure instances in
total, one per pair. Every input and output retains its original canvas, colors,
positions, and zero cells: 3 by 3 in the second training pair and 5 by 5 in the
others. Each input shows one figure of color 8, and each output shows the same
figure one row lower in color 2. Each object is that whole figure, the unit seen
first, and since the figure moves and changes its color as one, no finer object
is needed. The training figures are a 2 by 2 square in the top-left corner, a
single cell in the middle of the top row, and a horizontal bar of three cells in
the middle of the second row; the test figure is a vertical bar of three cells
with a fourth cell to the left of its middle, so it leaves two cells of its box
empty. The step is one row, not the figure's own height, which would take the
square down two rows, and not a fall to the bottom edge, which no training
figure reaches. The training pairs alone also fit moving the figure to the
middle rows of its canvas, rounded down, and rolling all rows down with
wraparound, as in `dataset.25ff71a9.json`. They fit a half turn or a mirror on
the way as well, because each training figure is its own mirror image. The rules
move the figure as it is by one row, the reading that assumes the least. The
class takes no `kind`: it takes `x`, `y`, `width`, `height`, `orientation`, and
`volume`, then `color` as its only descriptive property, with no cell list or
canvas size, as in
`of4cef55c1008 is Object(x=1, y=0, width=1, height=1, orientation=0, volume=1, color=8)`
for the single cell of the second training pair. The rules decide the kind from
the color, in the one statement that the paragraphs on kinds above show:
`l9100`, a single shape as in `dataset.28bf18c6.json`, is a figure of color 8,
whatever its outline. One case, `if $Object.kind is l9100:`, holds the
transformation: `$Object.y is $Object.y@first + 1` moves the figure down one
row, as in `dataset.25ff71a9.json`, and `$Object.color is 2` gives it its new
color. A last case, `if $Object.kind is not l9100:` with the body
`$Object.volume is 0`, leaves any other object no cell, so it is not drawn. It
does not ask for `is unknown` because an implementation that leaves out the
color gives the kind `null`. No pair holds such an object. Each figure moves on
its own, so no population operation appears. The rules create one property,
`kind`, and leave `x`, `width`, `height`, `orientation`, and `volume` unchanged.
Native snapshots start with the pair's `canvas_width` and `canvas_height`, and
output snapshots are captured with the pair's implementation followed by
`Object[:]`. Input masks retain each pair's full-size input canvas and output
masks the complete output, each padded with `0` outside its figure; merging them
reproduces each pair's input and output. `output_canvas` is `EXACT` because each
output keeps its input's canvas, including the empty top row that `FIT` would
crop from every one of them. Orientation is the same in both states because no
figure turns: 90 for the bar, a horizontal line without a head, and 0 for the
other three. The objects, the deciding property, the rules, and the canvas mode
were fixed from the training pairs before the test pair was read, and the same
rules annotate it. The kinds are bare words, and with neither a class default
nor an error message the code holds no quote.

The dataset has no validation rule, because its rules assume nothing that a
correctly measured figure can break. A figure on the bottom row still gets a
whole, valid state one row lower, and the composed canvas grows by that row. A
check that the row below a figure is free would refuse one of the solver's own
copies: moved and turned, the bar of the third training pair reaches the bottom
row. Offline, the rules were run on 191 descriptions of the three training
figures with one thing wrong: a number, the orientation, or the color, two
properties swapped, one left out, a kind named, the canvas given for the figure,
or the figure itself left out or described twice. They refuse none and leave 30
undrawn, all 27 with a wrong color and the 3 without one. Another 39 still give
the right output, among them all 24 with a wrong or missing orientation, which
no rule reads. The other 122 do not: 27 put the figure in a wrong place or in
none, 92 give it a wrong width, height, or volume or leave one out, and 3 leave
out the figure. No rule can notice these. `agentic` compares the numbers and the
color with the figure's cells and refuses every wrong one, and its training
checks find a left-out color and a left-out figure. A left-out `x` or `y` it
refuses on the test input, and a left-out width, height, or volume changes no
drawing.

`dataset.a85d4709.json` annotates the four original training pairs from
`data\training\a85d4709.json`, in order, followed by its test pair, fifteen
marker instances in total, three per pair. Every input and output retains its
original 3 by 3 canvas, colors, positions, and zero cells. Each input holds
three gray cells of color 5, one in each row, on a background of zero cells.
In the training pairs they form one figure from the top row to the bottom row
whose cells touch through edges or corners: a diagonal line from the top-right
corner to the bottom-left corner, a vertical line down the right column, and,
in the third and fourth pairs, the same chevron pointing right, in the left
two columns and in the right two. Each output paints every row as a
solid horizontal bar, 1 cell tall and as wide as the canvas, whose color is
decided by the column of that row's gray cell: 2 for the left column, 4 for
the middle column, and 3 for the right column, so no output cell is
zero. The whole gray
figure, the figure seen first, does not change as one: each of its rows takes
its own color, which no scalar property of a single figure object can state.
Its shape does not decide the colors either: the third and fourth training
figures are the same chevron one column apart, yet their rows turn 2, 4, and
2 and 4, 3, and 4. Each column instead gives the same color in every training
pair where it holds a gray cell, whichever figure that cell belongs to. Each
object is therefore one gray cell, the marker of its row, a single 1 by 1
point, listed from top to bottom, because the row is the unit in which every
output changes: each output row is a single color. The training pairs alone
also fit reading the vertical line of the second training pair as one
edge-connected object that widens into a solid 3 by 3 block, and reading the
colors by the canvas's edges, 2 at the left edge, 3 at the right edge, and 4
between them, because every canvas is 3 columns wide; the rules take one
marker per row in every pair and look the color up by column instead,
choices fixed from the training pairs before the test pair was read. The
class takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, and `volume`. Each marker has a `width`, `height` and
`volume` of 1. The class takes no color, column list or canvas size:
every marker is gray, which the rules never read, and the
marker's column is its `x`. Every implementation passes `kind=l7544` for its
marker, as in
`oa98bf6900c1c is Object(kind=l7544, x=2, y=0, width=1, height=1, orientation=0, volume=1)`
for the top marker of the first training input, so no instance takes the
default. One class-level `if`, `if $Object.kind is l7544:`, selects the markers
and holds all five rules, which set the
orientation, introduce one property, `fill_color`, absent before the rules
run, widen the marker into its bar, and move `x` to the left edge, 0, while
`y` keeps the marker's row. Its condition reads the live kind, which never
changes, because no rule assigns `kind`, so each marker keeps its input kind in
its output.
The rules
share one `if` because separate `if` rules with the same condition text
replace each other, so separate guards would give every instance, which the
solver creates after the rules, only the last rule. `fill_color` is
`[2, 4, 3][$Object.x@first]`: the list holds one color per column of the
3-column canvases, from left to right, and indexing it with the marker's input
column picks its row's color, anchored with `@first` because another rule
moves `x`. `width` becomes `canvas_width`, reading the canvas's width from the
solver's `canvas_width`, as `dataset.d037b0a7.json` reads `canvas_height`,
while `height` stays the marker's 1 because the bar is one row tall, and
`$Object.volume is $Object.width * $Object.height` counts the bar's 3 cells. The `if`
body runs its rules in order for each marker, so this count follows the rule
that widens the bar; in reverse order it would count the marker's single
cell. The bar's ends come from the canvas, not the population: in the second
training pair every marker lies in the right column, yet every bar spans the
whole row. Each bar depends only on its own marker, and the training pairs
show no relation between markers, so no population operation appears. The
guard selects no object of another kind, so an object that keeps the default
`default`, or takes an invented kind such as `l5555`, is left unchanged: its
output state equals its input state, and the
rules raise no error. The rules create no other property and leave `y` and
`height` unchanged, so each marker's output state adds only `fill_color` to
its input state's keys, keeps its input kind, its `width` and `volume` turn
3, its `x` turns 0, and its `orientation` 90. Native
snapshots
start with the pair's `canvas_width` and `canvas_height`, and output snapshots
are captured with all of the same pair's implementations together, followed by
`Object[:]`. Kinds
identify the geometry: `l7544` is a single point, as in
`dataset.0ca9ddb6.json` and `dataset.d037b0a7.json`, which each marker keeps as
its bar's kind. Input
masks retain each pair's full-size 3 by 3 input canvas, padded with `0`
outside the marker, and output masks the complete 3 by 3 output, padded with
`0` outside the bar; merging them reproduces each pair's input and output.
`output_value.x` and `output_value.y` record the bar's nonzero bounding-box
origin, the left end of its marker's row, and
`output_value.width`/`output_value.height`, 3 and 1, equal the bar's size.
`output_canvas` is `EXACT` because each output keeps its input's 3 by 3
canvas; with no zero cell in any output, `FIT` would frame the same grids.
Orientation is 0 in the input state because the marker is a single
point, and 90 in the output state, where `$Object.orientation is 90` sets it,
because the bar is a horizontal line without a head, which points along its
horizontal axis. The test pair follows the training pairs at the same level and
is annotated by the same rules.

The declarations open with the validation rule
`if not exactly 1 other in Object: other.y is $Object.y:`, which holds every
marker to a row of its own: the counting quantifier of
[NUC 176](../docs/nuc-0176.md) counts the pair's objects in the marker's row, the
marker itself included, and `not` negates it. The rule below fills the marker's
whole row with the color of its column, so a second marker in the same row
would claim that row too. Nucleoid checks the population as each instance is
added. A shared row triggers
`throw 'Object {{$Object.id}} shares row {{$Object.y}} with another object'`.
No rule changes `y`, so the condition reads it live.

`dataset.a87f7484.json` annotates the four original training pairs from
`data\training\a87f7484.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.a87f7484.json`, twenty-one figure instances in
total: 3, 4, 5, 4, and 5. The inputs retain their original canvases of 9 by 3, 3
by 12, 3 by 15, 12 by 3, and 15 by 3, rows by columns, and the outputs theirs of
3 by 3, cell for cell. Each input is a strip of square panels, across or down,
with one figure in each, every figure in a color of its own. All but one have
the same shape, and the output is that odd one alone. In all five pairs it also
has the most cells. The rules compare shapes, because the other figures are
alike cell for cell, which a rule about the number of cells would leave to
chance.

Each object is one whole figure, listed from left to right or from top to
bottom, so nothing finer is needed. The class is that of
`dataset.662c240a.json`, and the masks and the snapshots are as in
`dataset.88a62173.json`. `points` lists the `[column, row]` places of the
figure's cells in its box, in reading order, so figures of one shape have equal
lists in any color and place, as in
`o03de3c6e38a5 is Object(x=0, y=6, width=3, height=3, orientation=0, volume=8, points=[[0, 0], [1, 0], [2, 0], [0, 1], [2, 1], [0, 2], [1, 2], [2, 2]])`
for the odd figure of the first training pair. The paragraphs on kinds above
show how the rules tell the odd figure, `l5747`, from a repeated one, `l4098`.
Three conditional values then move the odd figure to the output's origin and
leave every other one no cell; the paragraph on `dataset.7b7f7511.json` says why
they are not `if` cases. The rules create one property, `kind`, and give the
same states in every order of the figures and of the rules that was tried.

Two validation rules follow the kind validation. One asks for one point per
input cell, as in `dataset.0520fde7.json`. The other,
`if Object.distinct(figure => figure.points).length > 2:`, refuses a third
shape, with which a second figure can count as odd and be drawn over the first.
Asking for exactly one odd figure, as `dataset.88a62173.json` does, would refuse
right strips in some orders of their figures. Offline, the rules refuse 787 of
1,463 wrong descriptions of the training figures, and 662 still give the right
output. `agentic` notices the other 14 by measuring the cells, except the 4 that
describe the odd figure twice. Of 537 other divisions of the training grids into
objects, the rules refuse all but the four into single cells, which draw
nothing. Without the three rules that throw, 517 would give a wrong picture.

`output_canvas` is `FIT`, because each output is one panel of its input, and the
odd figure reaches all four edges of its panel in every pair; one that did not
would lose the panel's empty edges. Orientation is 0 in both states, because no
figure is a line, a corner, or a chevron. The rules were fixed from the training
pairs before the test pair was read, except the one on the length of `points`.
It was added afterwards, on a study of the training pairs that was complete
before, and changes no state. The messages of the three rules that throw are the
dataset's only quotes.

`dataset.a9f96cdd.json` annotates the four original training pairs from
`data\training\a9f96cdd.json`, in order, followed by its test pair, five
point instances in total, one per pair. Every input and output retains its
original 3 by 5 canvas, 3 rows of 5 columns, with its colors, positions, and
zero cells. Each input holds a single color-2 point on a
background of zero cells: in the second column of the middle row, at the
right end of the bottom row, in the middle of the top row, and in the fourth
column of the middle row in the training pairs, and at the right end of the
middle row in the test pair. Each output replaces the point with its
four diagonal neighbors, the
corners of the 3 by 3 box centered on it, each in a color of its own: 3 at the
top left, 6 at the top right, 8 at the bottom left, and 7 at the bottom right,
while the point's own cell turns 0. Corners that would fall outside the canvas
are cut off: all four remain in the first and fourth training pairs, only the
top-left corner in the second, whose point sits in the canvas's bottom-right
corner, the two bottom corners in the third, whose point sits on the top row,
and the two left corners in the test pair, whose point sits on the right edge.
Each object is therefore the input's color-2 figure, the figure seen first, a
single point, which becomes the ring of its remaining
corners: every corner's position and color follow from
the point and the canvas alone, and no corner exists in the input, so no
corner is an object of its own. The figure's box is the bounding box of the
corners that remain, not the 3 by 3 box clamped to the canvas: the third
training point lies on the top row, so the clamped box would start at that
row, which holds no corner, while its corners lie only in the row below. The
class takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, and `volume`, where `width` and `height` are the column and
row counts of the object's box and `volume` the number of its nonzero cells,
each 1, and no descriptive property, with no color or canvas
size: every object has color 2, which the rules never read.
Each implementation passes `kind=l7544` first and `width=1, height=1`
right after `y`, such as
`kind=l7544, x=1, y=1, width=1, height=1, orientation=0, volume=1` for the
first training input, so no instance takes the default.
One class-level `if`, `if $Object.kind is l7544:`, selects the points
and holds six rules that turn every point into its figure. Its condition reads
the live kind, which never changes, because no rule assigns `kind`, so each
point keeps its input kind in its output, and the rules
share one `if` because separate `if` rules with the same condition text
replace each other, so separate guards would give every instance, which the
solver creates after the rules, only the last rule.
`$Object.corner_colors is [[3, 6], [8, 7]]` introduces `corner_colors`, which is
absent before the rules run: the corners' colors as they lie around the
point, the top row's left and right corners first and then the bottom row's.
Four of the other rules move the box onto the remaining corners. `x` becomes
`min of [$Object.x@first - 1, $Object.x@first + 1].filter(column => column >= 0 and column < canvas_width)`,
the leftmost of the two corner columns, one left and one right of the point,
that lie on the canvas, reading the canvas's width from the solver's
`canvas_width`, as `dataset.a85d4709.json` does; `y` becomes the topmost of
the two corner rows, one above and one below the point, that lie on the
canvas, filtered the same way with `canvas_height`. `width` becomes the
`max of` the same filtered columns minus the new `x`, plus one, and `height`
the `max of` the same filtered rows minus the new `y`, plus one, so the box
ends at the rightmost corner column and the bottommost corner row on the
canvas. The `if` body runs its rules in order for each point, so these two
follow the rules that set the new `x` and `y`. The `@first` anchors read the
point's input column and row, because
the rules move `x` and `y`. The higher-order `filter` keeps the corners'
columns and rows that lie on the canvas, and `min of` and `max of` take the
ends of what it keeps. The filtered list is written out in each rule that
uses it rather than stored, because a property such as `$Object.columns`, read
by `$Object.x is min of $Object.columns` while it reads `$Object.x@first`, raises
`TypeError("Circular Dependency")` in the accepted runtime. The last rule,
`$Object.volume`, multiplies the `length` of the same filtered columns by that of
the filtered rows, one cell for each corner on the canvas: 4, 1, 2, and 4 in
the training pairs and 2 in the test pair. Each figure
depends only on its own point and the canvas, and every pair holds one object,
so no population operation appears. The training pairs alone also fit
clipping at fixed rows and columns, because every canvas is 3 by 5; the rules
read `canvas_width` and `canvas_height` instead, a choice fixed from the
training pairs before the test pair was read. The guard selects no object of
another kind, so an object that keeps the default `default`, or takes an
invented kind such as `l5555`, is left unchanged: its output state equals its
input state, and the rules raise no error. The rules
create no other property, so each point's output state adds only
`corner_colors` to its input state's keys, keeps its input kind, its
`volume` counts the remaining corners, and its `x`, `y`, `width`, and
`height` become
the remaining corners' box: origin 0 and 0, 3 columns by 3 rows, in the first
training pair; 3 and 1, 1 column by 1 row, in the second; 1 and 1, 3 columns
by 1 row, in the third; 2 and 0, 3 columns by 3 rows, in the fourth; and 3
and 0, 1 column by 3 rows, in the test pair. The rules give the same states
when they are declared after the instances, but not with the body's rules in
reverse order, since the `width` and `height` rules read the new `x` and `y`.
Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and
output snapshots are captured with all of the same pair's implementations
together, followed by `Object[:]`. Kinds identify the geometry: `l7544` is a
single point, as in `dataset.0ca9ddb6.json`, `dataset.d037b0a7.json`, and
`dataset.a85d4709.json`, which each point keeps as the kind of its figure,
the four corners of a 3 by 3 box around its empty center, in the colors of
`corner_colors`. Input masks retain each pair's full-size 3 by 5 input canvas,
padded with `0` outside the point, and output masks the complete 3 by 5
output, padded with `0` outside the remaining corners; merging them
reproduces each pair's input and output. `output_value.x` and `output_value.y`
record the figure's nonzero bounding-box origin, and
`output_value.width`/`output_value.height` equal its size, so the solver
places each crop without a negative offset or a grown canvas.
`output_canvas` is `EXACT` because each output keeps its input's 3 by 5
canvas, while `FIT` would crop every output to its corners, such as the
single cell of the second training output. Orientation is 0 in both states
because the point is symmetric and the figure is not turned: its corner
colors keep their places on the canvas in every pair, so `corner_colors`, not
`orientation`, records them. The test pair follows the training pairs at the
same level and is annotated by the same rules.

`dataset.aabf363d.json` annotates the two original training pairs from
`data\training\aabf363d.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.aabf363d.json`, six instances in total, a
figure and a point per pair. Every input and output retains its original 7 by 7
canvas, colors, positions, and zero cells. The inputs show a figure of 12, 12,
and 15 cells in colors 2, 3, and 8, and a lone cell in the bottom left corner,
in colors 4, 6, and 2. Each output is the figure alone, in its place but in the
lone cell's color.

The whole grid as one object would fall short, because one part of it goes and
the other stays, and nothing finer than these two is needed. Class, masks, and
snapshots are made as in `dataset.f76d97a5.json`, and the figure takes its color
with that dataset's statement,
`$Object.color is (the point in Object: point.kind is l7544).color`. The `else`
of the same `if` leaves the point no cell, so its output mask is empty. The
rules create only `kind`, `output_canvas` is `EXACT`, and orientation is 0 in
both states.

Two training pairs leave much open: of 48,048 readings that were tried, 228 give
both outputs. All keep the figure in its place and take the lone cell away, but
the new color could also be twice the number of the old one, 4 for 2 and 6 for
3, and the lone cell could be known by its corner or its higher color number.
The rules read a color as a name, not a number, and know the cell by its size,
which the solver's practice copies keep, while they move it out of its corner.
They do not ask for the smaller object, because they run as each object is
added, and the figure, listed first, would be the smallest until the point
follows. So a marker of two cells would leave both objects without a color.

The validation rule is that of `dataset.f76d97a5.json`, with a point for the
ground: a second point would leave the figure without a color. Its message is
the dataset's only quote. Offline, the rules gave the right output for 184 of
319 divisions of the training grids into objects of one color each, and refused
the other 135, in which a cell of the figure is an object of its own. Of 397
wrong descriptions they refused 14, and 282 still gave the right output.
`agentic` notices 87 of the others by measuring the cells, but not the last 14,
which leave out a color or a volume, give the point a word or a list for its
color, or join the two objects. The rules give the same states in any order.
They were fixed from the training pairs before the test pair was read, and they
annotate it unchanged.

`dataset.aedd82e4.json` annotates the four exact original training pairs from
`data\training\aedd82e4.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.aedd82e4.json`, sixteen figure instances in
total (2, 3, 3, and 3 per training pair and 5 in the test pair). Every input and
output retains its original canvas, colors, positions, and zero cells: 3 by 3, 4
by 4, 5 by 4, and 3 by 3 in the training pairs and 5 by 4 in the test pair, rows
by columns. Each input shows a few color-2 figures on a background of zero
cells, and its output leaves the whole scene in place and recolors only the lone
cells: every figure of a single cell turns color 1, 6 of the 11 training
figures, while every larger figure keeps color 2. Each object is one whole
figure, the unit seen first, whose cells touch through edges, listed in reading
order of each figure's first cell: a 2 by 2 block and a single cell in the first
training pair; a T of four cells and two single cells in the second; a C of five
cells, a single cell, and a row of three cells in the third; and a corner of
three cells and two single cells in the fourth. Cells that touch only at a
corner belong to separate figures, which the first and fourth training pairs
settle: each of their single cells touches another figure at a corner, so
joining cells across corners would make either input one figure of five cells,
with no single cell left to turn. The class takes the optional `kind` first,
then the standard entries `x`, `y`, `width`, `height`, `orientation`, and
`volume`, then `color` as its only descriptive scalar, as in
`dataset.9565186b.json`, with no cell list, output color, or canvas size.
`width` and `height` are the column and row counts of the figure's bounding box,
from 1 and 1 for a single cell to 3 and 2 for the T and 2 and 3 for the C, and
`volume` is its number of cells, 1 to 5. Every implementation passes
`kind=l9100`, a single shape, first, whatever the figure's outline and number of
cells, as in
`kind=l9100, x=0, y=2, width=1, height=1, orientation=0, volume=1, color=2` for
the first training pair's single cell, so no instance takes the default, and no
label sets apart the figures that change. The one-cell regions of
`dataset.9565186b.json`, `dataset.9af7a82c.json`, and `dataset.d631b094.json`
take `l9100` the same way; `l7544`, a single point, belongs to datasets whose
objects are all points, such as `dataset.d037b0a7.json`. One conditional
class-level rule, `if $Object.kind is l9100 and $Object.volume is 1:` with the
body `$Object.color is 1`, states the whole transformation and its reason: every
figure made of one cell is color 1. Nucleoid itself makes the distinction, from
a property that the solver measures on the figure's own cells. The condition
joins a kind guard and the cell count with `and`, both with the comparison `is`
of [NUC 86](../docs/nuc-0086.md), and reads live values, because no rule changes
the kind or `volume`; the rule reads no color, so it rewrites `color` without an
`@first` anchor. It needs no test of `width` or `height`, because one cell fills
a 1 by 1 box, and no `else`, which would only restate the color that the larger
figures already have. The figure's own count decides, not its rank among the
figures: the row of three in the third training pair has fewer cells than the C,
yet it keeps its color, so the comparison of `dataset.9565186b.json`, which
turns every outnumbered region, would turn the row as well. The training pairs
alone also fit turning the smallest figures of each pair, because every training
input holds a single cell, and turning every figure of fewer than three cells,
because no training figure has two; the rule names the only cell count that
changes in any training pair, a choice fixed from the training pairs before the
test pair was read. Each figure changes on its own, whatever else its grid
holds, so no population operation appears, and the states are the same in every
instance order, with the rule declared before or after the instances. An `if`
that looked for the smallest figure would depend on that order: a class-level
`if` keeps its effect when its condition later turns false, so a large figure
constructed before any smaller one would stay color 1. The dataset has no
validation rule, because the solver measures `volume` itself and no relation
between figures enters the rule. An object of any other kind, such as the
default `default` or an invented kind such as `l5555`, does not match the guard,
so even a single cell of that kind keeps its input state, and the rule raises no
error. The rule creates no property and leaves `x`, `y`, `width`, `height`,
`orientation`, `volume`, and the kind unchanged, since a figure keeps its cell
when it changes color, so input and output states share the same keys, and a
recolored figure's output state differs from its input state only in `color`.
Native snapshots start with the pair's `canvas_width` and `canvas_height`, and
output snapshots are captured with all of the same pair's implementations
together, followed by `Object[:]`. Input masks retain each pair's full-size
input canvas and output masks the complete output, each padded with `0` outside
its figure; merging them reproduces each pair's input and output.
`output_value.x` and `output_value.y` record the figure's nonzero bounding-box
origin, unchanged from its input. `output_canvas` is `EXACT` because each output
keeps its input's canvas; the figures of every output reach all four of its
edges, so `FIT` would frame the same grids. Orientation is the direction each
figure points, the same in both states because no figure turns: 90 for the rows
of three and two cells, horizontal lines without a head; 315 for the fourth
training pair's corner and 45 for the test pair's, which point toward their
vertices at the top left and top right of their boxes; and 0 for the single
cells, the block, the T, and the C. The test pair follows the training pairs at
the same level and is annotated by the same rules. The kinds of the guard and of
the implementations are bare words, so the class default `'default'` is the
dataset's only quote.

`dataset.b1948b0a.json` annotates the three original training pairs from
`data\training\b1948b0a.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.b1948b0a.json`, eight region instances in
total, two per pair. Every input and output retains its original canvas, colors,
and positions: 3 by 4, 6 by 4, and 3 by 6 in the training pairs and 4 by 4 in
the test pair, rows by columns, and no grid has a zero cell. Each input is a
mosaic of the same two colors, 6 and 7, that fills its canvas. Each output turns
every color-6 cell red, color 2, and keeps every color-7 cell. The whole mosaic,
the figure seen first, does not change as one: a single mosaic object could
state the change only as the change of one of its parts, and all objects would
be of one sort. The objects are therefore the two color regions that the mosaic
is made of, as in `dataset.c8f0f002.json`: each object is all the cells of one
color, whether or not they touch, listed in reading order of each color's first
cell: 6 and 6 cells of colors 6 and 7 in the first training pair; 13 and 11 of
colors 7 and 6 in the second; 10 and 8 of colors 7 and 6 in the third; and 7
and 9 of colors 6 and 7 in the test pair. The class takes no `kind`: it takes
`x`, `y`, `width`, `height`, `orientation`, and `volume`, then `color` as its
only descriptive scalar, with no parts list, output color, or canvas size. No
implementation names a kind, as in
`x=0, y=0, width=4, height=3, orientation=0, volume=6, color=6` for the color-6
region of the first training input. The rules decide the kind from the region's
color. After the fallback `$Object.kind is unknown`,
`if $Object.color@first is 6:` selects `l3397`, the region that is repainted,
and `if $Object.color@first is 7:` selects `l9389`, the region that stays.
Nothing else tells the two apart. In every pair both have the same box, the
whole canvas, and orientation 0. Both have 6 cells in the first training pair,
so it is neither the smaller nor the larger region that changes. The first cell
of the canvas belongs to the repainted region in the first training pair and to
the other one in the second and third. The two kinds say what a region is in its
mosaic, not its geometry, which is the same for both, so neither takes `l9100`,
the kind of the regions in the original pairs of `dataset.c8f0f002.json`.
The kind validation follows the selections: a region of either kind that covers
the whole canvas throws
`'Region {{$Object.id}} of kind {{$Object.kind}} must leave part of the canvas to the other color'`,
as the paragraphs on validation above describe. In the training pairs a region
leaves 6 to 13 cells to the other.
Two cases transform the regions, and both read the live kind.
`if $Object.kind is l3397:` with the body `$Object.color is 2` turns the
repainted region red. The region that stays needs no case, because it keeps its
color. A region in any other color, or one whose implementation leaves the color
out, fits no selection and stays `unknown`. An unknown object is not drawn, so
`if $Object.kind is unknown:` with the body `$Object.volume is 0` leaves it no
cell. No pair holds such a region. That last case has to follow both selections,
and the fallback has to precede them, while the validation and the recoloring
may stand anywhere among the declarations. Each region changes on its own,
whatever the other one is, so no population operation appears, and the states
are the same in every instance order, with the rules declared before or after
the instances. The training pairs alone also fit reading each edge-connected
piece as an object, 5, 9, and 7 pieces, because the rules read only a piece's
color, and, because every training grid holds the same two colors, turning red
every region that is not color 7. The rules take each color as one region, the
unit in which the output changes, and name the one color that changes, choices
fixed from the training pairs before the test pair was read. The rules create
one property, `kind`, and leave `x`, `y`, `width`, `height`, `orientation`, and
`volume` unchanged, since a region keeps its cells when it is repainted, so an
output state differs from its input state in `kind` and, for a repainted region,
in `color`. Native snapshots start with the pair's `canvas_width` and
`canvas_height`, and output snapshots are captured with all of the same pair's
implementations together, followed by `Object[:]`. Input masks retain each
pair's full-size input canvas and output masks the complete output, each padded
with `0` outside its region; merging them reproduces each pair's input and
output. `output_value.x` and `output_value.y` record the region's origin,
unchanged from its input. `output_canvas` is `EXACT` because each output keeps
its input's canvas; with no zero cell to crop, `FIT` would frame the same grids.
Orientation is 0 in both states, because a region of scattered cells points
nowhere and none is turned. The test pair follows the training pairs at the same
level and is annotated by the same rules. The kinds are bare words and the class
has no default, so the validation's message is the dataset's only quote.

`dataset.b8cdaf2b.json` annotates the four original training pairs from
`data\training\b8cdaf2b.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.b8cdaf2b.json`, five hat instances in total,
one per pair. Every input and output retains its original canvas, 3 by 3, twice
5 by 5, 7 by 7, and 9 by 9 in the test pair, its colors, positions, and zero
cells. Each object is the one figure of its grid, a hat on the bottom edge: a
bar as wide as the grid, whose middle cells have a color of their own, and a cap
over exactly these, in the color of the free ends, the brim. In the output, the
inner color leaves the cap's two upper corners as rays, up and outward at 45
degrees, each as long as the brim is wide on its side. The hat itself stays.

The class takes the six standard properties. The one case says how the rays run
and lets the box and the volume grow with them:

```nuc
$Object.ray_color is inner
$Object.ray_corners is [($Object.orientation + 315) % 360, $Object.orientation + 45]
$Object.ray_length is ($Object.width@first * $Object.height@first - $Object.volume@first) / 2
```

`inner`, a bare word as `opposite` in `dataset.93b581b8.json`, is the color
inside the hat. The corners are named by the angles of the orientations: a ray
leaves the cap's corner of that name and ends in the same corner of the new box.
The cells that the input's box leaves empty lie over the brim, half of them on
each side, so half their number is the brim's width. Masks and native snapshots
are made as in `dataset.62c24649.json`, and `output_canvas` is `EXACT`.

In every pair the brim ends at the edge of the grid, so the pairs do not tell
whether a ray stops with the brim or runs on to the edge. The rules take the
brim. With it, the solver's practice copies, turned by 90 degrees on a larger
canvas, come out as the training outputs turned alike, and with the edge only
one of the four would. A hat points toward its cap, and the box grows that way;
in every pair that is 0, in both states.

The validation rule, `if $Object.kind is not l9100:`, asks for a whole hat, as
`dataset.ea786f4a.json` does for a whole plate, and its message is the dataset's
only quote. The rules give the same states in any order. They were fixed from
the training pairs before the test pair was read, and they annotate it
unchanged. Offline, they refused 542 of 544 divisions of the training hats; the
other two cut one hat into two pieces with the numbers of a hat. Of 314 wrong
descriptions they refused 194, and 54 still gave the right output. `agentic`
notices 62 of the other 66 by measuring, but not the last 4, hats said to point
down.

`dataset.ba26e723.json` annotates the five original training pairs from
`data\training\ba26e723.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.ba26e723.json`, six figure instances in total,
one per pair. Every input and output retains its original canvas of 3 rows and
10, 11, 11, 13, 14, and 17 columns, cell for cell. Each input shows one figure
of color 4 that runs across the whole grid: a full middle row with a tooth in
every column, up and down by turns. In the output every third column of the
figure has turned to color 6, counted from the left edge and starting with the
first one.

The training pairs settle this. Of 32 properties of a cell, such as its row, its
neighbors, and its place in its row, only its column counted from the left,
modulo 3, decides the color of all 118 training cells by itself. Counted from
the right, the recolored columns are the first, the fourth, and so on in two
pairs, but the second, the fifth, and so on in the other three. One thing stays
open: every figure starts at the left edge, so the count could also start at the
figure's own first column. The rules start at the edge of the grid, for the
reason that the paragraphs on `dataset.d406998b.json` give.

Each object is the whole figure, the one seen first, so nothing finer is needed.
Single columns as objects would give the same outputs, but the training pairs
would take 59 objects instead of five. The class, the masks, the snapshots, the
`else`, and the output canvas, `EXACT`, are as in `dataset.46442a0e.json`. One
`if $Object.kind is l9100:` names the columns that change and their new color,
as in `dataset.d406998b.json`:

```nuc
$Object.recolored_columns is (0..<canvas_width)[::3]
$Object.new_color is 6
```

The slice takes every third column from the first one on, `[0, 3, 6, 9]` in the
first training pair. A column stands for both of its cells, because the two
always change together. The box and the volume stay the same, and `orientation`
stays 0, because the figure points nowhere. The rules create `kind`,
`recolored_columns`, and `new_color`. They were fixed from the training pairs
before the test pair was read, and they annotate it unchanged.

The dataset has no validation rule, because its rules assume nothing that a
correctly measured object can break. Offline, all 560 divisions of the training
figures into objects that were tried gave the right output. Counted from each
object's own first column, only 39 did. Of 430 descriptions of the figures with
one thing wrong, 341 still gave the right output, 89 drew nothing, and none drew
a wrong picture. `agentic` refuses every wrong place, size, and volume by
measuring, but it does not compare the colors of such a drawing: it took a
figure left as it was and one with the wrong columns recolored. The solver's
synthesized copies stand upright, three columns wide, and the rules recolor only
their last column.

`dataset.bbc9ae5d.json` annotates the five original training pairs from
`data\training\bbc9ae5d.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.bbc9ae5d.json`, six bar instances in total,
one per pair. Every input retains its original canvas of one row and 6, 8, 10,
or 12 columns, and every output its original canvas of as many columns and half
as many rows, cell for cell. Each input shows one bar, in one color, at its left
end. In the output it comes down as a staircase: the bar stays on top, and each
row below it is one cell longer than the row above.

The training pairs settle this. Of 2,377 formulas for the number of rows from
the columns and the bar's length, only half the columns fits all five, and of
599,004 ways to draw the rows, six give all five outputs. These six differ only
in what no pair shows: whether the left end moves out past the edge of the grid
as well, and whether a row that would pass the right edge ends there, ends the
figure, or widens the grid. The rules keep the left end and end such a row at
the edge, so the output's size follows from the grid alone, as in every pair.

Each object is that bar, the only figure in the input, so nothing finer is
needed. But its staircase is no rectangle, and a box and a volume do not tell it
from others: 7,744 figures share those of the second output. So the rules also
list how wide each row is, from the top down and counted from `x`, as `width`
is:

```nuc
$Object.height is canvas_width / 2
$Object.row_widths is (0..<$Object.height).map(row => min of [$Object.width@first + row, canvas_width - $Object.x])
$Object.width is max of $Object.row_widths
$Object.orientation is 0
$Object.volume is sum of $Object.row_widths
```

The number of rows is stated once, and the box and the volume follow from the
list, so they stay right where a row ends at the edge. `sum of` is a noun query
of [NUC 75](../docs/nuc-0075.md), like `max of`. `orientation` is stated because
a bar of two or more cells is a line at 90, while a staircase points nowhere.
The class and the last case, `if $Object.kind is unknown:`, are those of
`dataset.a3df8b1e.json`. `output_canvas` is `EXACT`: the composed canvas starts
as the input's single row and grows down to hold the staircase, as in
`dataset.8be77c9e.json`. The rules create `kind` and `row_widths`. They were
fixed from the training pairs before the test pair was read, and they annotate
it unchanged.

The dataset has no validation rule, because every bar in one row gets its
staircase wherever it lies. An odd number of columns has no whole half, so
Nucleoid refuses its range of rows. The solver's synthesized copies of the bars
of two or more cells stand upright, so they stay `unknown` and are not drawn,
while those of the two single cells get their staircases. Offline, of 454
descriptions of the training bars with one thing wrong, 131 still gave the right
output, 221 drew nothing, 36 could not be drawn, and 66 gave a wrong output.
`agentic` notices 308 of these 323 by measuring, but not the 15 that leave out
the width, the height, or the volume. All 11 ways to divide a training bar into
unbroken parts gave the right output, because the parts' rows together fill
those of the whole bar.

`dataset.bc1d5164.json` annotates the five original training pairs from
`data\training\bc1d5164.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.bc1d5164.json`, twenty-three figure instances
in total, three in the fifth training pair and four in each of the others. Every
input retains its original 5 by 7 canvas, 5 rows of 7 columns, and every output
its original 3 by 3 canvas, with their colors, positions, and zero cells. Each
input shows small figures of one color in the corners of the grid, around an
empty middle row and an empty middle column. The fifth training pair leaves the
lower left corner empty. Each output closes the grid up to 3 by 3. Every figure
stays in its corner, so the figures on the right move four columns to the left,
the lower ones move two rows up, and the figures overlap where they meet in the
middle. That is how the grid reads as a whole, and the rules say just that. The
training pairs settle the two steps. Of the 35 ways to combine a step to the
left with a step up on this canvas, only this one gives any training output, and
it gives all five. The steps belong to the grid and not to the figures: the
figures lie farther apart in some pairs than in others, and the steps stay the
same. Pushed together until they share one row and one column, the figures give
only the first two training outputs. The pairs leave open how the size of the
output follows from the size of the input, because all training inputs have the
same size, so the rules name the 3 rows and the 3 columns that are left. The
objects are the whole figures, listed in reading order. The whole grid as a
single object would fall short, because its parts move by different distances
and none of its numbers says how many cells meet. Nothing finer is needed,
because a figure keeps its shape. The class takes no `kind`. It takes only the
standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`, with
no color, cell list, or canvas size, because a figure's cells travel in its
masks, as in
`o36005d5dc213 is Object(x=5, y=3, width=2, height=2, orientation=315, volume=3)`
for the lower right figure of the first training pair.

The rules decide the kind from the place and the box, in the one statement that
the paragraphs on kinds above show. `l9100` is a single shape, as in
`dataset.dae9d2b5.json`, which slides one figure onto another. Two cases move
the figures. `if $Object.kind is l9100 and $Object.x@first >= canvas_width / 2:`
holds for a figure in the right half of the grid, and its body
`$Object.x is $Object.x@first - (canvas_width - 3)` moves it to the left by the
columns that the grid loses.
`if $Object.kind is l9100 and $Object.y@first >= canvas_height / 2:` with the
body `$Object.y is $Object.y@first - (canvas_height - 3)` moves a figure in the
lower half up by the rows that the grid loses. The lower right figure takes both
steps, and the upper left one neither. No case leaves an `unknown` object
undrawn, because the validation rule refuses it. Each figure moves on its own,
so no population operation appears. The rules create one property, `kind`, and
leave `width`, `height`, `orientation`, and `volume` unchanged. They give the
same states in every order of the rules and of the figures, with the rules
declared before or after them. Native snapshots start with the pair's
`canvas_width` and `canvas_height`, and output snapshots are captured with all
of the same pair's implementations together, followed by `Object[:]`. Input
masks retain each pair's full 5 by 7 input canvas and output masks the complete
3 by 3 output, each padded with `0` outside the figure. The figures have 1 to 3
cells in boxes of 1 or 2 rows and columns. Where figures meet in the output,
their masks overlap, so the training outputs have 7, 2, 1, 0, and 1 cells fewer
than their inputs, and the test output has as many as its input. All figures of
a pair have one color, so merging the masks in any order reproduces each pair's
input and output. `output_canvas` is `FIT`, because each output is smaller than
the input canvas that `EXACT` keeps, and in every pair the closed figures reach
all four edges of the output. Orientation is the same in both states, because no
figure is turned: 0 for the nine single cells, 90 for the four horizontal lines,
45 and 135 for two diagonals each, and, for the six corners, 45 and 225 twice
and 135 and 315 once. The objects, the deciding properties, the rules, and the
canvas mode were fixed from the training pairs before the test pair was read,
and the same rules annotate it, although two of its figures stand one cell away
from an edge of their corner, which no training figure does. The kinds are bare
words and the class has no default, so the message of the validation rule is the
dataset's only quote.

The validation rule `if $Object.kind is not l9100:` follows the rule that
decides the kind and requires every object to lie in one corner. The two cases
depend on it: an object that reaches across the middle starts to the left of it
or above it, so the rules would leave it there, with part of it outside the 3 by
3 output. It triggers
`throw 'Object {{$Object.id}} must lie in one corner of the canvas, clear of its middle row and middle column'`.
The rule asks for `is not l9100` instead of `is unknown` because an
implementation that leaves out the width or the height gives the kind `null`.
One that leaves out `x` or `y` fails in the range, whose bounds must be
integers. The rule holds for the solver's synthesized copies, and all nineteen
validate in the workbench. Offline, the rules were run on 1,981 divisions of the
training grids into objects, every division of the last three grids and 500
random ones of each of the first two, with each object described by its own
cells. They give the right output for 19 and refuse the other 1,962, all of
which would give a wrong picture without the validation rule. The 19 are those
that keep to the corners, so a figure that is described in parts still moves
correctly. The rules were also run on 1,140 descriptions of the nineteen
training figures with something wrong: a number or the orientation, two numbers
swapped, one property left out, a kind named, the canvas given as the box, or a
figure left out, described twice, joined with others, or cut into its cells.
They refuse 274, of which 124 pass the solver's measuring: the 48 that join
figures and the 76 that leave out `x`, `y`, the width, or the height. Another
254 still give the right output, 152 of them with a wrong or missing
orientation, which no rule reads. The other 612 end in a wrong picture or in
numbers that do not fit it, against 844 without the validation rule. `agentic`
refuses 578 of these by measuring the cells, and its training checks notice the
15 that leave out a figure. The last 19 leave out the volume, which changes no
drawing.

`dataset.bd4472b8.json` annotates the three original training pairs from
`data\training\bd4472b8.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.bd4472b8.json`, eight row instances in total,
two per pair. Every input and output retains its original canvas, 8 by 3, 10 by
4, 6 by 2, and 12 by 5, rows by columns, cell for cell. Each input shows a row
of different colors at the top, a gray line across the grid below it, and an
empty field. In the output the field is full of stripes as wide as the grid.
From top to bottom they take the colors of the top row from left to right, again
and again until the grid ends.

The training pairs settle this. Of 4,800 ways to repeat the colors in the field,
only this one gives all three outputs. Exactly two rounds of the colors would
draw the same pictures, the test pair's too, but no object shows that number, so
the rules run to the end of the grid.

The objects are the two rows, the figures seen first, and nothing finer is
needed. The whole picture as one object falls short: each of its columns holds
two colors, and its state cannot say which of them a stripe takes. The class
takes only the standard entries, as in `dataset.46442a0e.json`. One
`if $Object.kind is l9100:` makes the top row and its stripes one figure:

```nuc
$Object.source_columns is (0..<canvas_height - 1 - Object.max(row => row.y)).map(stripe => stripe % $Object.width)
$Object.height is canvas_height
$Object.orientation is 0
$Object.volume is $Object.width * (1 + $Object.source_columns.length)
```

The first statement gives each row below the lowest object the column whose
color its stripe takes, `[0, 1, 2, 0, 1, 2]` in the first training pair. It asks
for the lowest object because a search for the line by its kind would find
`null` when the line is cut or described twice. The last statement, which has to
follow the first, counts the row and its stripes, so the output mask leaves the
line's row empty. No rule changes the line, and a last case,
`if $Object.kind is unknown:`, leaves any other object no cell. A top row whose
implementation leaves out `y` or the height has the kind `null` instead. It
keeps its cells, and `agentic` refuses it. The rules create `kind` and
`source_columns` and give the same states in every order. Orientation is 90 for
both rows, because a row whose cells all differ in color has no single head, and
0 for the striped figure. `output_canvas` is `EXACT`. The rules were fixed from
the training pairs before the test pair was read, and they annotate it
unchanged.

The dataset has no validation rule. The pieces of a cut line leave the top row
its right state, so a rule that refused them would only restate their kind.
Offline, `agentic` refused 304 of 376 descriptions of the training rows with one
thing wrong, and 66 still gave the right output. The other 6 leave out the width
or the volume of the top row and draw a wrong picture. Of all 4,358 divisions of
the training grids into objects, only the one used here gives the right output,
and `agentic` noticed none of the 78 others tried. Its synthesized copies turn
both rows into columns, which stay `unknown` and pass undrawn.

`dataset.bda2d7a6.json` annotates the three original training pairs from
`data\training\bda2d7a6.json`, in order, followed by its two test pairs, in the
single canonical `dataset\dataset.bda2d7a6.json`, five picture instances in
total, one per pair. Every input and output retains its original canvas, 6 by 6
in two training pairs and one test pair and 8 by 8 in the other two, cell for
cell. Each input shows square rings one cell wide, one inside the other, around
a center of 2 by 2 cells, in three colors, of which 0 is one in every training
pair. In the output the rings stay in place and their colors trade: in the order
in which they first appear from the edge inward, each color becomes the one
before it, and the first the last.

Of 416 ways to find a ring's new color, 24 give all three training outputs, and
they agree wherever three colors follow each other in the same turn from ring to
ring, as in every pair. The rules trade the colors because rings of one color
then still share one afterwards, as the outermost ring and the center of the
third pair do.

The figure seen first is the whole picture, so it is the one object. One object
for each color falls short, because color 0 trades too and has no cell to
describe. The class adds `ring_colors`, which the paragraphs on kinds above
describe. The first object is
`o4d397cda8273 is Object(x=0, y=0, width=6, height=6, orientation=0, volume=32, ring_colors=[3, 2, 0])`.
One `if $Object.kind is l9100:` changes it:

```nuc
$Object.ring_colors is $Object.ring_colors@first.map(color => $Object.ring_colors@first.distinct()[$Object.ring_colors@first.distinct().indexOf(color) - 1])
$Object.width is 2 * $Object.ring_colors.dropWhile(color => color is 0).length
$Object.height is $Object.width
$Object.x is $Object.x@first + ($Object.width@first - $Object.width) / 2
$Object.y is $Object.y@first + ($Object.height@first - $Object.height) / 2
$Object.volume is (those ring in 1..=$Object.ring_colors.length: $Object.ring_colors[-ring] > 0).sum(ring => 8 * ring - 4)
```

Index -1 names the last item, so the first color takes the last one. The state
settles every cell: the first colored ring lies along the edge of the box, each
next one a cell further in, and a ring of color 0 stays empty. The box shrinks
or grows around its own center, so the solver's synthesized copies keep their
place, and those of all three training pairs validate. The rules create `kind`
alone and give the same state in every order. They were fixed from the training
pairs before the test pairs were read, and they annotate them unchanged.
`output_canvas` is `EXACT`.

No pair shows two colors or more than three, a wider ring or a larger center;
listed as rings of equal color, they trade in the same way. The validation rule
refuses a picture that is not alone on its canvas, a list whose colored rings do
not add up to `volume`, as in most pictures that are not square or have an odd
side, and a list that starts further in than the edge of the grid, such as
`[7, 6]` for the second pair. Its message is the dataset's only quote. Offline,
it refused all 524 divisions of the training grids into several objects and 319
of 500 descriptions with one thing wrong. Of the others, 39 still gave the right
output, `agentic` notices 98, and 44 give a ring a wrong color or exchange two
rings, which nothing measures.

`dataset.bdad9b1f.json` annotates the two original training pairs from
`data\training\bdad9b1f.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.bdad9b1f.json`, six line instances in total,
two per pair. Every input and output retains its original 6 by 6 canvas, cell
for cell. Each input shows two short lines, a vertical one of color 8 and a
horizontal one of color 2. Each output runs both through the whole grid as a
cross, with color 4 in the cell where they meet. The whole picture falls short
as an object, because its box does not say in which corner the lines would meet
or which color each has. So each object is one line, two cells in the input and
six in the output.

One `if` per kind gives the horizontal line the whole width of the canvas and
the vertical one its whole height, whichever way they grow. An `if` for both
kinds says where they meet:

```nuc
$Object.crossing is [(the column in Object: column.kind is l8001).x, (the row in Object: row.kind is l3058).y]
```

`crossing_color` is 4, and `volume` is the width times the height. Both lines
draw the crossing, because the pairs give no reason to prefer one: each output
mask has 6 cells, the two overlap in that one, and merging them in either order
gives the 11 cells of the output. The rules create `kind`, `crossing`, and
`crossing_color`. Orientation stays the line's axis, 0 or 90. The class, the
`else`, and the output canvas, `EXACT`, are as in `dataset.46442a0e.json`. The
rules were fixed from the training pairs before the test pair was read, and they
annotate it unchanged.

The validation rule
`if not exactly 1 line in Object: line.kind is $Object.kind:` requires each
object to be the only one of its kind. With two lines in one direction, `the`
would leave a `null` in `crossing`. The rule also refuses two `unknown` objects,
such as a line described cell by cell, but not a line without a partner, for the
reason that the paragraphs on `dataset.f76d97a5.json` give.

`dataset.beb8660c.json` annotates the three original training pairs from
`data\training\beb8660c.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.beb8660c.json`, twenty-two bar instances in
total: seven, four, three, and eight. Every input and output retains its
original canvas of 10 rows and 7 columns, 7 and 4, 3 and 3, and 11 and 8 in the
test pair, cell for cell. Each input shows bars one row high, each in a row and
a color of its own. The output piles them up in the lower right corner, all
against the right edge, the longest at the bottom and each other one on the next
longer one.

Of 2,100 ways to order the bars, to place the pile, and to keep a bar where it
is, 90 give all three outputs. All of these go by length, and they agree on
grids like those of the pairs, where the lengths are the whole numbers from 1 to
the number of columns and the longest bar, in color 8, already fills the lowest
row. So the pairs leave open whether a bar's row comes from its rank or from its
length alone. The rules take the rank, because the outputs show a pile without a
gap, and with the length alone a missing length would leave one.

Each object is one bar, the figure seen first, and one case moves them all:

```nuc
if $Object.kind is l8001:
    $Object.x is canvas_width - $Object.width
    $Object.y is canvas_height - $Object.height - count bar in Object: bar.volume > $Object.volume
```

A bar lies against the right and the lower edge, one row higher for every longer
bar. So the longest gets the lowest row without a case of its own. The bars
change nothing but their places, so the class asks for no color. `volume` stands
for the length because it is the same for an upright bar, as the solver's
synthesized copies are. Those lie over each other, but each state says what to
draw and where, and all of them validate.

The rules create `kind` alone, keep the orientation, 90 for a longer bar and 0
for a single cell, and give the same states in every order. They were fixed from
the training pairs before the test pair was read, and they annotate it
unchanged. `output_canvas` is `EXACT`, which keeps the empty rows above the
pile.

The validation rule asks for one whole bar with a length of its own. Two bars of
one length would get the same row, and each part of a bar would count as a bar.
Its message is the dataset's only quote. No pair shows two bars in one row, a
bar in two colors, or a longest bar higher up, and the rules pile up such bars
too. Offline, they refused all 592 divisions of the training grids into other
objects and 249 of 500 wrong descriptions. Of the others, 239 still gave the
right output, most of them with a wrong place or orientation, which no rule
reads, and `agentic` notices the last 12 on any input.

`dataset.c59eb873.json` annotates the three original training pairs from
`data\training\c59eb873.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.c59eb873.json`, four picture instances in
total, one per pair. Every input retains its original canvas of 3, 2, 4, and 5
rows and as many columns, and every output its own, with twice as many. Each
input holds one picture of several colors that reaches all four edges of its
grid, with 7, 4, 9, and 13 cells. Each output shows it at twice its scale: every
cell has become a block of two by two cells in its color, and what was empty
stays empty. The whole picture grows as one object, so nothing finer is needed.

Each training pair settles this alone: of the 256 to 4,294,967,296 ways to show
one input row in each output row and one input column in each output column,
only one gives the output. The training pairs leave open whether the factor is
fixed, since the number of colors that fill a single cell is 2 in all of them as
well, and they show no picture that is not square or stays clear of an edge. The
rules take the fixed factor and enlarge the whole grid from its top-left corner.
In these pairs the cells of all ten colors grow from there, and those of only
three from their own corner as well.

Four copies of the input, as in `dataset.46442a0e.json`, would have the same box
and volume. So the rules name the scale, and the place, the box, and the volume
follow from it:

```nuc
if $Object.kind is l9100:
    $Object.scale is 2
else:
    $Object.scale is 0
$Object.x is $Object.scale * $Object.x@first
$Object.y is $Object.scale * $Object.y@first
$Object.width is $Object.scale * $Object.width@first
$Object.height is $Object.scale * $Object.height@first
$Object.volume is $Object.scale ** 2 * $Object.volume@first
```

The kind decides only the scale, as it decides only the `points` in
`dataset.cf98881b.json`, and an object of no kind has the scale 0, which leaves
it no cell. The power `**`, which no other dataset uses, says that the number of
cells grows with the square of the scale. With a rule of its own for each
number, the states are the same in every order of the rules. A conditional value
in place of the `if` would raise `Circular Dependency`, because the kind reads
the place and the size. `orientation` stays, because an enlarged picture points
where it did. The rules create `kind` and `scale`. The class, the masks, the
snapshots, the kind `l9100`, and the output canvas, `EXACT`, are as in
`dataset.46442a0e.json`. The rules were fixed from the training pairs before the
test pair was read, and they annotate it unchanged.

The dataset has no validation rule, because each object grows on its own, and
the rules assume nothing that a correctly measured object can break. Offline,
all 535 divisions of the training pictures that were tried gave the right
output, against 12 with each object enlarged from its own corner. Of 260
descriptions of them with one thing wrong, 118 still gave it, 90 drew nothing,
and `agentic` notices the other 52 on any input. Its synthesized copies start
one row and one column further in, and their enlarged pictures two. But it
compares only the box and the volume of a drawing with the state, so it did not
notice four copies of the input drawn instead. Only `scale` tells the two apart.

`dataset.c8f0f002.json` annotates the three original training pairs from
`data\training\c8f0f002.json`, in order, followed by its test pair and, at
the user's request, one synthesized use case, thirteen region instances in
total, three per original pair and one in the use case. Every original input
and output retains its canvas, colors, and positions: 3 by 6, 3 by 4, and 3
by 5 in the training pairs and 3 by 5 in the test pair, rows by columns, and
no original grid has a zero cell. Each original input is a mosaic of the
same three colors, 1, 7, and 8, that fills its canvas. Each original output
turns every color-7 cell gray, color 5, and
keeps every color-1 and color-8 cell, so 3 of the 9 training regions turn
gray, one per pair. The whole mosaic, the figure seen first in
`dataset.3c9b0459.json` and `dataset.74dd1130.json`, does not change as one:
its color-7 cells turn gray while its other cells keep their colors, which a
single mosaic object could state only cell by cell, through a list of its
cells' colors. The objects are therefore the color regions the mosaic is made
of, as in `dataset.9565186b.json`: each object is all the cells of one color,
whether or not they touch, listed in reading order of each color's first
cell: 6, 5, and 7 cells of colors 1, 8, and 7 in the first training pair; 6,
5, and 1 cells of colors 7, 1, and 8 in the second; 6, 5, and 4 cells of
colors 1, 8, and 7 in the third; and 4, 8, and 3 cells of colors 1, 7, and 8
in the test pair. The color decides, not the count: color 7 has the most
cells in the first and second training pairs, 7 of 18 and 6 of 12, and the
fewest in the third, 4 of 15. Every training color-7 region lies in two or
three edge-connected pieces, among them a single cell in the bottom-left
corner of the first training input, and every piece turns gray. The training
pairs alone also fit reading each edge-connected piece as an object, 6, 7,
and 8 pieces in the training pairs, because the rule reads only a piece's
color, and, because every training grid holds the same three colors, turning
gray every region that is neither color 1 nor color 8; the rules take each
color as one region, the unit in which every output changes, since all cells
of a color share one output color, and name the one color that changes,
choices fixed from the training pairs before the test pair was read. The class
takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, and `volume`, then `color` as its only descriptive scalar, as in
`dataset.0d3d703e.json`, with no parts list, output color, or canvas
size, so no input property names the output color.
`width` and `height` are the column and row counts of the region's bounding
box, the nonzero bounding box of its input mask, from the single color-8 cell
of the second training pair, 1 by 1, to 5 columns by 3 rows, and `volume` is
the region's number of cells. Each implementation passes its region's kind
first, `kind=l9100` for a known color, and `width` and `height` right after
`y`, such as
`kind=l9100, x=1, y=0, width=5, height=3, orientation=0, volume=5, color=8`
for the color-8 region of the first training input, so no instance takes the
default. One conditional class-level rule,
`if $Object.kind is l9100 and $Object.color@first is 7:` with the body
`$Object.color is 5`, turns every color-7 region of kind `l9100` gray. Its
condition joins a kind guard and the color test with `and`, and both use
`is`, the spelling of `==` from [NUC 86](../docs/nuc-0086.md), which an `if`
header reads as an operator. The condition reads the region's input color
with an `@first` anchor because the body rewrites `color` itself, as
`dataset.0d3d703e.json` reads `$Object.color@first`, and its kind without one,
because no rule rewrites the kind. A region of any other color or kind keeps
its color because a false condition leaves its target untouched, so the rule
states only the change; the conditional expression
`5 if $Object.kind is l9100 and $Object.color@first is 7 else $Object.color@first`
would give the same states but restate every other region's color. Each
region's change depends only on its own kind and color, and no relation
between regions decides it, so no population operation appears. The guard
selects no region of another kind, so a region that keeps the default
`default`, or takes an invented kind such as `l5555`, keeps its color: its
output state equals its input state, and the rules
raise no error. The rule names color 7, and the training pairs show colors 1,
7, and 8, so a region whose color is not one of those is unknown: the use
case, the dataset's last pair, holds one color-3 region on an otherwise zero
3 by 5 canvas, in the shape of the third training pair's color-8 region, with
`kind=unknown, x=1, y=0, width=3, height=3, orientation=0, volume=5, color=3`.
It does not match the gray rule's guard. An unknown object is not drawn, so a
second block, `if $Object.kind is unknown:` with the body
`$Object.volume is 0`, leaves it no cell: its output state keeps color 3, its
position, and its 3 by 3 box with `volume` 0, and its output mask and the
pair's output are empty.
The rule gives the same states when it is declared after
the instances. The rules create no property and leave `x`, `y`, `width`,
`height`, `orientation`, and the kind unchanged, since a region keeps its cells
when it turns gray, so input and output states share the same keys, and a gray
region's output state differs from its input state only in `color`. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with all of the same pair's implementations together,
followed by `Object[:]`. The kind `l9100` is a single shape, as in
`dataset.28bf18c6.json`, `dataset.9565186b.json`, and `dataset.d631b094.json`,
in both states. Input masks retain each pair's full-size input canvas and
output masks the complete output, each padded with `0` outside its region;
merging them reproduces each pair's input and output. `output_value.x` and
`output_value.y` record the region's origin, unchanged from its input.
`output_canvas` is `EXACT` because each output keeps its input's canvas; with
no zero cell to crop, `FIT` would frame the same grids. Orientation is 0 in
both states because no region is turned. The test pair follows the training
pairs at the same level, and the use case follows the test pair, all annotated
by the same rules.

`dataset.c9e6f938.json` annotates the three original training pairs from
`data\training\c9e6f938.json`, in order, followed by its test pair, four
pattern instances in total, one per pair. Every input retains its original
3 by 3 canvas and every output its original 3 by 6 canvas, 3 rows of 6
columns, with their colors, positions, and zero cells. Each input holds one
pattern of color-7 cells on a background of zero cells: 4, 2, and 1 cells in
the training pairs and 4 in the test pair. Each object is that whole pattern,
the figure seen first, whether or not its cells touch: the first training
pattern's top cell touches the rest only at a corner, and so does the test
pattern's bottom-right cell; the same rules would mirror each separate piece
as well. Each output sets the whole input grid beside its left-right mirror
image on a canvas twice as wide: the input reappears unchanged in the left
three columns, and its column c reappears as column 5 - c, so every output
row reads the same from right to left as from left to right. Each pattern is
therefore joined by its mirror image across the canvas's right edge, the line
between columns 2 and 3, and keeps its color, its rows, and its place. The
mirror line is the canvas's edge, not the pattern's own: the third training
pattern is a single cell in the left column of the middle row, so its mirror
image lies in the right column of the output, four empty columns away, while
mirroring across the pattern's own right edge, which doubles its width,
reproduces only the first and second training pairs, whose patterns reach the
canvas's right edge. Repeating the grid to the right without mirroring it
reproduces no training output, and a half turn of the grid placed to the
right reproduces only the second and third, whose inputs are top-bottom
symmetric. These choices were fixed from the training pairs before the test
pair was read; the puzzle is the left-right counterpart of
`dataset.8be77c9e.json`, which stacks its grid over its top-bottom mirror
image. The class takes the optional `kind` first, then only the standard
entries `x`, `y`, `width`, `height`, `orientation`, and `volume`. `width` and
`height` are the column and row counts of the pattern's box, the nonzero
bounding box of its input mask: 2 and 3 for the first training pattern, 2 and 1
for the second, 1 and 1 for the third, and 3 and 3 for the test pattern;
`volume` is the number of the pattern's cells. Every implementation passes
`kind=l9100` for its pattern, so no instance takes the default. The class
takes no color, parts list or canvas size. The masks carry the pattern's
cells, and the rules read the canvas's width from `canvas_width`. Each
implementation passes `width` and `height` right after `y`, such as
`kind=l9100, x=1, y=0, width=2, height=3, orientation=0, volume=4` for the
first training input.
One class-level `if`, `if $Object.kind is l9100:`, selects the patterns of kind
`l9100`, a single shape, and its two statements turn
each of them into the figure it forms with its mirror image. The condition reads
the live kind, which never changes, because no rule assigns `kind`, so each
pattern keeps its input kind in its output, and the statements share one block
because separate `if` rules with the
same condition text replace each other, as
[Control Flow](../docs/README.md#8-control-flow) states, so separate guards
would keep only the last statement.
`$Object.width is 2 * (canvas_width - $Object.x@first)` grows the box right to
the mirror image of its left column: twice the distance from the pattern's left
column to the canvas's right edge, so the mirror line lies at the box's
center. That gives 4 columns for the first and second training patterns,
which start in the second column, and 6 for the third training pattern and
the test pattern, which start in the left column. The rule reads the canvas's
width as `dataset.8be77c9e.json` reads its height, anchored with `@first` to
read the pattern's input column, as there, although no rule moves `x`.
`$Object.volume is 2 * $Object.volume@first` counts the pattern's cells with their
mirror images. The rules leave `x`, `y`, `height`, and `orientation`
unchanged, because the mirror image keeps the pattern's rows and the figure
starts at the pattern's left column. They state no `mirror_axis`, the property
of `dataset.74dd1130.json`: the box grows only in `width`, to the right, so
an axis would restate it. A pattern of any other kind, such as the default
`default` or an invented kind such as `l5555`, is left unchanged: the condition
selects no such pattern and no other rule exists, so its output state equals
its input state. Each grid
holds a single pattern and shows no relation between objects, so no
population operation appears, and no rule reads an object of another kind.
The guard's statements give the same states in reverse order, and the guard
gives them when it is declared after the instances. The rules create no
property, so input and output states share the same keys, and they differ
only in `width` and `volume`. Native snapshots start with the pair's
`canvas_width`
and `canvas_height`, and output snapshots are captured with the pair's
implementation followed by `Object[:]`. Kinds identify the geometry: `l9100` is a
single shape, as in `dataset.28bf18c6.json` and `dataset.8be77c9e.json`, which
each pattern keeps when it grows into its figure.
Input masks retain each pair's full-size 3 by 3
input canvas and output masks the complete 3 by 6 output, with zero cells
padded `0`; with one pattern per grid, each mask equals its pair's grid, and
merging them reproduces each pair's input and output. `output_value.x` and
`output_value.y` record the figure's nonzero bounding-box origin,
1 and 0 in the first training pair, 1 and 1 in the second, 0 and 1 in the
third, and 0 and 0 in the test pair.
`output_value.width`/`output_value.height` equal its size, 4 and 3, 4 and 1,
6 and 1, and 6 and 3. `output_canvas` is `EXACT`, which keeps the input's
3 rows and grows the composed canvas right to retain the figure, as
`dataset.8be77c9e.json` grows its canvas down, while `FIT` would crop the
empty left and right columns from the first and second training outputs and
the empty top and bottom rows from the second and third. The composed canvas
grows only to the figure's rightmost cell, though, so it reaches the outputs'
6 columns only when the pattern starts in the left column, as in the third
training pair and the test pair. The first and second training patterns start
one column right, so their outputs end in an empty column that neither mode
frames: `EXACT` composes them 5 columns wide. Framing each output on the world
model's canvas, twice `canvas_width` columns by `canvas_height` rows, needs a
solver change. Orientation is the same in both states because the pattern is
not turned: its mirror image is part of the figure, not a
turn. It is 90 in the second training pair, whose 2-cell row and 4-cell
figure are horizontal lines without a head, and 0 in the other pairs, where
the third training pattern is a single cell and the other patterns and
figures are neither lines, corners, nor chevrons.
The test pair follows the training pairs at the same level and is annotated by
the same rules.

`dataset.cbded52d.json` annotates the three original training pairs from
`data\training\cbded52d.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.cbded52d.json`, thirty-six tile instances in
total, nine per pair. Every input and output retains its original 8 by 8 canvas,
cell for cell. Each input shows nine tiles of 2 by 2 cells in three rows and
three columns, all of color 1 but for a few marks, single cells in other colors.
In the output, a mark that the two outer tiles of a row or a column share, the
same color at the same place, appears on the tile between them as well, and
everything else stays.

The training pairs show this seven times, and twice that a mark shared by two
opposite corner tiles does nothing. Of 474 ways to spread the marks, 48 give all
three outputs, and they part only in cases that no pair shows, such as marks
that differ at the two ends, equal marks in neighboring tiles, or a new mark
that makes another pair. In these the rules add nothing.

The figures seen first are the tiles, so they are the objects. The whole picture
as one object gives the training outputs too, but its rule names a distance in
cells, and of 60 made-up grids with tiles of other sizes and gaps it drew five
right, the tiles all 60. The class adds `marks`, which the paragraphs on kinds
above describe. The first object is
`oa3e0e296a5b8 is Object(x=0, y=0, width=2, height=2, orientation=0, volume=4, marks=[[1, 0, 4]])`.
One `if $Object.kind is l9100:` changes a tile:

```nuc
$Object.marks is (those start in Object, mark in start.marks@first, end in Object: mark in end.marks@first and start.x + end.x is 2 * $Object.x and start.y + end.y is 2 * $Object.y and (start.x is end.x or start.y is end.y)).map(shared => shared.mark).distinct()
```

A tile has the marks that two tiles share when it lies midway between them in a
row or a column, and, as the middle between itself and itself, its own. The list
names every cell of another color, in an order that says nothing, and the rest
of the tile stays. The solver's synthesized copies validate, because the marks
turn with their tiles. The rules create `kind` alone and give the same states in
every order, apart from that within a list. They were fixed from the training
pairs before the test pair was read, and they annotate it unchanged.
`output_canvas` is `EXACT`.

The validation rule asks for full tiles of one size, whose corners the rules
compare, and for one mark at most on each cell. So it also refuses what no pair
shows, a row and a column that bring two colors to one cell, or a new mark on a
mark of another color. Its message is the dataset's only quote. Offline, it
refused 547 of 559 divisions of the training grids into objects; the other 12,
the tiles themselves or all tiles cut alike, gave the right output. It also
refused 216 of 500 descriptions with one thing wrong. Of the others, 99 still
gave the right output, `agentic` notices 116, and 69 misstate a mark, which
nothing measures.

`dataset.ce4f8723.json` annotates the four original training pairs from
`data\training\ce4f8723.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.ce4f8723.json`, fifteen instances in total,
three per pair. Every input retains its original 9 by 4 canvas, 9 rows of 4
columns, and every output its original 4 by 4 canvas, cell for cell. The grids
are laid out like those of `dataset.99b1bc43.json`: a color-1 figure in the
upper panel, a color-2 figure in the lower one, and a color-4 wall between them.
Each output lays the lower panel over the upper one and paints color 3 every
cell that at least one of the two figures covers. The training pairs settle
this: of the 1,024 explanations counted for that dataset, only this one gives
all four outputs.

Here the big picture is enough: one whole figure slides over the other, and
their merged masks show every cell that either covers. That falls short in
`dataset.99b1bc43.json` and `dataset.6430c8c4.json`, but it is the whole change
here, as in `dataset.dae9d2b5.json`, whose two panels stand side by side without
a wall. The objects are the upper figure, the wall, and the lower figure. Each
figure holds all the cells of its panel, 6 to 11 of them in a box 4 rows high
and 3 or 4 columns wide. No object lists its cells, so the class takes only the
standard entries, as in `dataset.46442a0e.json`. The rules decide the kind as
the paragraphs on kinds above describe, and one `if` slides and paints both
figures:

```nuc
if $Object.kind is l9100:
    $Object.y is $Object.y@first % ((canvas_height + 1) / 2)
    $Object.fill_color is 3
else:
    $Object.volume is 0
```

The first statement counts a figure's rows from the top of its own panel, so the
upper figure stays and the lower one moves up by a panel and the wall, without a
condition that says which is which. A figure keeps its size, volume, and
orientation, and its output mask shows all of its own cells. The two output
masks share 5, 6, 6, and 2 cells in the training pairs and 5 in the test pair,
always in one color, so they merge in either order. The `else` leaves the wall
and an `unknown` object no cell. The rules create `kind` and `fill_color`, read
no other object, and give the same states in every order. `output_canvas` is
`FIT`, and in every pair the merged figures reach all four edges of the panel.
Orientation is 90 for the wall, a horizontal line without a head, and 0 for
every figure. The rules were fixed from the training pairs before the test pair
was read, and they annotate it unchanged. The code holds no quote.

The dataset has no validation rule. A figure clear of the wall's row slides as a
whole, however it is cut into objects, and an object that reaches across that
row is `unknown` and not drawn. A rule that refused it would only restate its
kind, and on 11 rows it would refuse the wall's own synthesized copy. The copies
of these training pairs all stand on 10 rows and fare as those on 10 rows do in
`dataset.99b1bc43.json`. Offline, the rules were run on 548 divisions of the
training grids into objects, 500 of them random. They give the right output for
all 276 in which no object reaches across the wall's row. For the other 272,
they draw nothing in 138 and a wrong picture in 134. Of all 809 descriptions of
the twelve training objects with one thing wrong, 595 still give the right
output, the 12 without `y` raise an error, 4 draw nothing, and 198 give a wrong
picture. `agentic` refuses 166 of these by measuring the cells and notices 24 in
its training checks. The last 8 leave out the `x` of a figure, which it refuses
on the test input. With no output to compare there, it would miss a figure
without its height, or one joined with the wall or with the other figure.

`dataset.cf98881b.json` annotates the five original training pairs from
`data\training\cf98881b.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.cf98881b.json`, thirty instances in total,
five per pair. Every input retains its original canvas of 4 rows and 14 columns,
and every output its original 4 by 4 canvas, cell for cell. Each input shows
three 4 by 4 panels side by side with a color-2 wall between them, and a figure
in each: color 4 on the left, 9 in the middle, and 1 on the right. The output
lays the panels over each other, the left one on top.

The training pairs settle this. Every combination of figures on one place
occurs, always with the same color, and that holds for no other of the 512 ways
to turn or mirror the three panels. They leave open whether the order goes by
place or by color, because each color has the same place in every pair. The
rules go by place, which the solver measures, so they take more or fewer square
panels in any colors as well.

The objects are the two walls and the three figures, each of 4 to 11 cells in a
box 2 to 4 rows high and 3 or 4 columns wide. The big picture, three whole
figures that slide onto one panel, falls short: it does not say which of them is
seen where two meet, and their masks would give one cell two colors. So each
object also lists its cells in `points`, as in `dataset.99b1bc43.json`, but a
figure stays whole:

```nuc
if $Object.kind is l9100:
    $Object.points is those point in $Object.points@first.map(point => [point[0] % (canvas_height + 1), point[1]]): none figure in Object: figure.x@first < $Object.x@first and point in figure.points
else:
    $Object.points is []
```

The first statement slides a figure onto the first panel and keeps the cells
that no figure further left shows. It reads their finished lists, so the lists
settle from left to right, and an empty one hides nothing. Five more statements,
without a guard, take the box and the volume from the list, spelled as in
`dataset.6430c8c4.json`. So each output state lists exactly what its object
shows, in the object's own color. The walls and the middle figure of the fifth
training pair show nothing: their list is empty, their volume 0, and their box
`null`. The rules create only `kind`, keep the orientation, 0 for every object,
and give the same states in every order. They were fixed from the training pairs
before the test pair was read, and they annotate it unchanged. `output_canvas`
is `FIT`, and in every pair the cells reach all four edges of the panel.

The validation rule and its message, the dataset's only quote, are those of
`dataset.99b1bc43.json`. No rule refuses an object that reaches across a wall,
because the solver's synthesized copies hold some, such as the turned walls. No
copy raises an error, and each shows the left figure whole. Offline, the rules
gave the right output for all 73 of 498 divisions of the training grids in which
no object reaches across a wall, and for 18 of the other 425. Of 500 wrong
descriptions they refused 106, and 231 still gave the right output. Of the last
163, `agentic` notices 83 on any input and 76 only by the output of a training
pair. It misses four, with a point in a wrong place inside the figure's box.

`dataset.d037b0a7.json` annotates the three original training pairs from
`data\training\d037b0a7.json`, in order, followed by its test pair, eleven
point instances in total (3, 3, 2, and 3 per pair). Every input and output
retains its original 3 by 3 canvas, colors, positions, and zero cells. Each
object is one nonzero input cell, a single 1 by 1 point of its own color,
listed in reading order; no two points of a pair share a column, so their bars
never overlap. Each output extends every point downward into a vertical bar of
its color, from the point's row to the bottom row of the canvas, so each bar is
1 to 3 cells tall and a point on the bottom row stays a single cell. The class
takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, `volume`, and `color` as its only descriptive scalar, with
no canvas size. Each point has a `width`, `height` and `volume` of 1.
Every implementation passes `kind=l7544` for its point, as in
`o7ed0b8b9b5eb is Object(kind=l7544, x=2, y=0, width=1, height=1, orientation=0, volume=1, color=6)`,
so no instance takes the default.
One class-level `if`, `if $Object.kind is l7544:`, selects the points, of kind
`l7544`, and its statements
grow the point's `height` into the bar's, `canvas_height - $Object.y@first`,
reading the canvas's height from the solver's `canvas_height`, and count the
bar's cells with `$Object.volume is $Object.width * $Object.height`. The condition reads
the live kind, which never changes, because no rule assigns `kind`, so each
point keeps its input kind in its output, and the statements share one block because separate `if` rules with
the
same condition text replace each other, as
[Control Flow](../docs/README.md#8-control-flow) states, so separate guards
would keep only the last statement. The body runs its statements in order, so
the `volume` statement follows the `height` statement it reads; in the reverse
order it would count only the point's input cell. The statements leave `x`,
`y`, and `width` unchanged because the point is the bar's top cell and the bar
is one column wide. The `@first` anchor of the `height` statement reads the
point's input row, so the bar grows
from the point's input state even though no rule moves `y`; the rules create
no property, so input and output states share the same keys. The bottom edge
comes from the canvas, not the
population: the second training pair's lowest point lies on the middle row,
yet its bars reach the bottom row. No rule reads another object, so none
needs to leave out objects of another kind. An object of any other kind, such
as the default `default` or an invented kind such as `l5555`, is
left unchanged: the condition selects no such object and no other rule
exists, so its output state equals its input state. Native output
snapshots are captured with
all of the same pair's implementations together, followed by `Object[:]`. Kinds
identify the geometry: `l7544` is a single point, as in
`dataset.0ca9ddb6.json`, which each point keeps as its bar's kind. Input
masks retain each pair's full-size,
zero-padded input canvas; output masks retain each pair's full-size output
canvas padded with `0` outside the bar. `output_value.x` and `output_value.y`
record the bar's nonzero bounding-box origin, and
`output_value.width`/`output_value.height` equal the bar's size.
`output_canvas` is `EXACT` because each output keeps its input's canvas,
including the empty right column of the third training output. Orientation is
0 in both states because the points are symmetric and the bars are vertical.
The test pair follows the training pairs at the same level and is annotated by
the same rules.

`dataset.d10ecb37.json` annotates the three original training pairs from
`data\training\d10ecb37.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.d10ecb37.json`, four mosaic instances in
total, one per pair. The inputs retain their original canvases of 6 by 6, 8 by
8, 12 by 6, and 4 by 8, rows by columns, and the outputs theirs of 2 by 2, cell
for cell. Each input is a mosaic: one block of two by two cells fills the whole
grid, again and again, turned in all four ways. The output is the block in the
upper left corner, as it lies there.

Of 3,655 readings, which cut a piece out of the input, gather cells at equal
distances, or pick a block, five give all three outputs. The first is the corner
block itself. Two take another block of the first row and turn it back, which
works only because every first row of blocks begins with the same three turns.
One takes the turn seen most often, but in two pairs another turn is seen as
often. The last looks for the smallest block whose turns make up the grid. That
is 2 by 2 in every pair, so the pairs leave open whether the size is fixed. The
rules fix it, because no measured number of a mosaic gives the size of its
blocks, and mosaics of larger blocks are refused or cut wrongly.

Each object is the whole mosaic, the figure seen first. Nothing finer is needed,
because the block that stays has the same place and the same size in every pair.
One case cuts the mosaic down to it:

```nuc
if $Object.kind is l9100:
    $Object.width is 2
    $Object.height is 2
    $Object.volume is 4 * $Object.volume@first / ($Object.width@first * $Object.height@first)
```

The corner of the mosaic stays where it is, so `x` and `y` do not change. All
blocks hold the same number of cells, so the block's volume is its share of the
mosaic's: 3 in the first training pair, whose blocks have an empty cell, and 4
in the others. The state says which cells of the input stay, and whoever draws
the block copies their colors.

The rules create `kind` alone and give the same states in every order. They were
fixed from the training pairs before the test pair was read, and they annotate
it unchanged. `output_canvas` is `FIT`, because the block is smaller than its
grid. Orientation is 0 in both states. The shape convention would read the three
cells that the first pair keeps as a corner, 315, but no number of a mosaic says
where its blocks have their empty cell, so the rules derive no direction, as in
`dataset.f2829549.json`.

The validation rule asks for the whole mosaic as the only object. Offline,
without it, 168 of 556 divisions of the training grids drew a wrong picture;
with it, only the three whole mosaics remain. Of 500 wrong descriptions, the
rules refused 364, and 60 still gave the right output; `agentic` notices the
other 76 on any input. But the numbers do not say that the blocks are turns of
one another, so a full picture with even sides that is no mosaic is cut to its
corner as well. The message is the dataset's only quote.

`dataset.d13f3404.json` annotates the three original training pairs from
`data\training\d13f3404.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.d13f3404.json`, twelve point instances in
total, three per pair. Every input retains its original 3 by 3 canvas and every
output its original 6 by 6 canvas, cell for cell. Each output shows the input
picture with the trail it leaves as it slides diagonally down to the right. The
picture falls short as an object, because its box and volume do not say how many
cells the trail has. So each object is one stripe of the trail, a single cell in
the input and four to six in the output.

One `if $Object.kind is l7544:` draws the stripe from its point to the first
edge of a grid twice as wide and high. `x` and `y` stay, and `width`, `height`,
and `volume` become the smaller of the point's distances to the right and the
bottom edge. `orientation` becomes 135, the diagonal that falls to the right.
The rules create only `kind`. The class, the `else`, and the output canvas,
`EXACT`, are as in `dataset.46442a0e.json`. The rules were fixed from the
training pairs before the test pair was read, and they annotate it unchanged.
There is no validation rule, because each stripe depends on its own point alone.
No pair shows two points on one diagonal, where the later instance would cover
the other.

`dataset.d23f8c26.json` annotates the three original training pairs from
`data\training\d23f8c26.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.d23f8c26.json`, twelve instances in total,
three per pair. Every input and output retains its original canvas, colors,
positions, and zero cells: 3 by 3 in the first training pair, 5 by 5 in the
other two, and 7 by 7 in the test pair. Each input is a square of scattered
cells in several colors. Each output keeps the cells of the middle column, with
their colors and places, and clears both sides of it: 2 of 5, 4 of 13, and 3 of
11 cells stay in the training pairs and 4 of 17 in the test pair. Position alone
decides which column stays. It is not the fullest one, because in the first two
training pairs another column has as many cells. The training pairs alone also
fit the rightmost of the fullest columns, but the middle needs no count and no
rule for a tie. Every canvas has an odd number of columns; on an even one no
column is the middle one, and the rules would clear everything. The whole grid,
the figure seen first, does not change as one: part of it stays and the rest
vanishes. As a single object it would have to shrink to its middle column, and
no number that the solver measures gives that column's height or its count of
cells: the grids of the second and third training pairs have the same box, but
the middle column has 4 cells in 5 rows in one and 3 cells in 4 rows in the
other. Two objects, the middle column and everything beside it, would be the
fewest. But in every pair the box of everything beside it is the whole canvas,
so its numbers would not show whether it also took a cell of the middle column.
The objects are therefore the three parts of the grid, its left side, its middle
column, and its right side, listed from left to right, each all the cells that
lie there, whether or not they touch. The class takes no `kind`. It takes only
the standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`,
with no color, cell list, or canvas size, as in
`o55e7f00e44d4 is Object(x=2, y=0, width=1, height=5, orientation=0, volume=4)`
for the middle column of the second training pair. The rules decide the kind
from `x` and `width`, in the one statement that the paragraphs on kinds above
show: `l9389`, the region that stays, as in `dataset.b1948b0a.json` and
`dataset.d511f180.json`, is the middle column, and `l3142` a side. One case,
`if $Object.kind is not l9389:` with the body `$Object.volume is 0`, leaves
every other object no cell, so it is not drawn. It asks for `is not l9389`
instead of `is l3142` because an `unknown` object is not drawn either, nor is
one whose implementation leaves out the width, which gives it the kind `null`.
The middle column needs no case, because it keeps its cells. The rules create
one property, `kind`, and change only the `volume` of a side. They give the same
states in every order of the rules and of the instances, with the rules declared
before or after them. Native snapshots start with the pair's `canvas_width` and
`canvas_height`, and output snapshots are captured with all of the same pair's
implementations together, followed by `Object[:]`. Input masks retain each
pair's full-size input canvas and output masks the complete output, each padded
with `0` outside its object. The output mask of a side is empty, and merging the
masks reproduces each pair's input and output. `output_canvas` is `EXACT`
because each output keeps its input's canvas, including the empty columns on
both sides that `FIT` would crop. Orientation is 0 in both states: the objects
are single cells or groups of scattered cells, and the one column whose cells
all touch, in the first training pair, is a vertical line with a color of its
own at each end, so neither end is its head. The objects, the deciding
properties, the rules, and the canvas mode were fixed from the training pairs
before the test pair was read, and the same rules annotate it. The kinds are
bare words and the class has no default, so the message of the validation rule
is the dataset's only quote.

The validation rule
`if $Object.kind is unknown and any column in Object: column.kind is l9389:`
follows the rule that decides the kind and requires every object to lie in the
middle column or beside it. An object that reaches across the column may hold
some of its cells, which would vanish with it, and no number that the solver
measures says whether it does. It triggers
`throw 'Object {{$Object.id}} must lie in the middle column or beside it'`. The
rule refuses such an object only where another object is the middle column,
because the solver's synthesized copies are turned a quarter turn: a turned
column or side may reach across the middle of its canvas without a mistake. The
copies of the training pairs would also pass a rule that refuses every `unknown`
object, but only because their canvases, 4, 8, and 8 columns wide, have no
middle column. On canvases one column wider, that rule refuses all three pairs
of copies. Offline, the rules were run on all 52 ways to divide the five cells
of the first training grid into objects, each object described by its own
numbers. They give the right output for 4, refuse 26, and draw nothing for 22,
in which no object is the middle column. Without the validation rule, 20 give a
wrong picture. Of 1,000 random divisions of the other two training grids, 6 give
the right output, 514 are refused, and 480 draw nothing. None gives a wrong
picture, against 493 without the rule. The rules were also run on 415
descriptions of the nine training objects with one thing wrong: a number or the
orientation, two numbers swapped, one left out, a kind named, the canvas given
as the box, or the object itself left out, described twice, or joined with
another. They refuse 39 and draw nothing for 44. Another 269 still give the
right output, among them all 63 with a wrong orientation, which no rule reads,
and most of those with a wrong number for a side, which is not drawn. The other
63 do not: 47 give the middle column a wrong height or volume or leave one out,
13 put it in a wrong row or in none, and 3 put a side in its place. No rule can
notice these. `agentic` compares the numbers with the object's cells and refuses
every wrong one, and its training checks find the other descriptions that draw
nothing. A middle column without its row it refuses on the test input, and a
left-out height or volume changes no drawing.

`dataset.d406998b.json` annotates the four original training pairs from
`data\training\d406998b.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.d406998b.json`, five chain instances in total,
one per pair. Every input and output retains its original canvas of 3 rows and
10, 12, 13, 14, and 17 columns, cell for cell. Each input shows a chain of gray
cells that runs across the whole grid, one cell in every column and never two
neighbors in one row. In the output every second cell of the chain has turned to
color 3, counted from the right edge back and starting with the last one.

The training pairs settle this. Of 28 properties of a cell, such as its row, its
neighbors, and its place in its row, only its column counted from the right, odd
or even, decides the color of all 49 training cells by itself. Counted from the
left, the recolored cells are the second, the fourth, and so on in three pairs,
but the first, the third, and so on in the other. One thing stays open: every
column holds a cell, so the count could also start at the chain's own last
column or its last cell. The rules start at the edge of the grid, because then
any part of a chain is recolored as in the whole.

Each object is the whole chain, the figure seen first, so nothing finer is
needed. Two objects, the cells that change and those that stay, would give the
same outputs, but no input shows them apart, and the division would already hold
half of the answer. The class, the masks, the snapshots, the `else`, and the
output canvas, `EXACT`, are as in `dataset.46442a0e.json`. One
`if $Object.kind is l9100:` names the columns that change and their new color:

```nuc
$Object.recolored_columns is (0..<canvas_width)[::-2]
$Object.new_color is 3
```

The slice of [NUC 125](../docs/nuc-0125.md) takes every second column from the
last one back, `[9, 7, 5, 3, 1]` in the first training pair, so it fits grids of
odd and even width alike. A cell in any other column keeps its color, so the
rules do not repeat the gray. `new_color` has a name of its own for the reason
that the paragraphs on `dataset.e179c5f4.json` give for `ground_color`. The box
and the volume stay the same, and `orientation` stays 0, because a zigzag points
nowhere. The rules create `kind`, `recolored_columns`, and `new_color`. They
were fixed from the training pairs before the test pair was read, and they
annotate it unchanged.

The dataset has no validation rule, because its rules assume nothing that a
correctly measured object can break. Offline, all 532 divisions of the training
chains into objects that were tried gave the right output. Counted from each
object's own last column, only 39 did. Of 353 descriptions of the chains with
one thing wrong, 280 still gave the right output, 73 drew nothing, and none drew
a wrong picture. `agentic` refuses every wrong place, size, and volume by
measuring. Of a chain's drawing it checks the box, the volume, and the outline,
but not the colors: it refused one with a cell out of place, and took one left
gray and one with the other half recolored. The solver's synthesized copies
stand upright, three columns wide, and the rules recolor the middle column or
the outer two.

`dataset.d4469b4b.json` annotates the seven original training pairs from
`data\training\d4469b4b.json`, in order, followed by its two test pairs, in the
single canonical `dataset\dataset.d4469b4b.json`, nine pattern instances in
total, one per pair. Every input retains its original 5 by 5 canvas and every
output its original 3 by 3 canvas, with their colors, positions, and zero cells.
Each input shows one loose pattern of a single color: colors 2, 1, 3, 1, 2, 2,
and 3 with 9, 9, 10, 12, 14, 13, and 9 cells in the training pairs, and colors 1
and 3 with 10 and 8 cells in the test pairs. Each output is a figure in gray,
color 5, that has nothing of the pattern's form. It is one full row and one full
column of its canvas: a cross for color 1, a T for color 2, and a corner with
its vertex at the bottom right for color 3. The color alone names the figure.
The three training patterns of color 2 differ in form and in number of cells and
give the same T, while the first, the second, and the seventh training pattern
have 9 cells each and give the three different figures. The figure seen first,
the whole pattern, changes as one into the whole output, so the object is the
whole pattern, all colored cells of its grid, whether or not they touch. Nothing
finer is needed: no pair ties a piece of a pattern to a part of its figure, and
a piece described as an object of its own has the same color and gives the whole
figure again. The class takes no `kind`. It takes `x`, `y`, `width`, `height`,
`orientation`, and `volume`, then `color` as its only descriptive property, with
no canvas size, cell list, or name of a figure, as in
`o494f3404f8bf is Object(x=0, y=0, width=5, height=5, orientation=0, volume=9, color=2)`
for the first training pair. The rules decide the kind from the color, in the
first of the two statements that the paragraphs on kinds above show. `l1707` is
the orthogonal cross, as in `dataset.27a28665.json`, and `l6747` a corner, as in
`dataset.3aa6fb7a.json`. `l6924`, the T, is a kind of its own because no other
dataset names one: the same T in the use case of `dataset.27a28665.json` is
`unknown` there. One case,
`if $Object.kind is not unknown and $Object.kind is not null:`, draws the
figure, whichever it is. It sets `x` and `y` to 0, `width` and `height` to 3,
and `color` to 5. `$Object.volume is $Object.width + $Object.height - 1` counts
the cells of a row and a column that share one.
`$Object.orientation is 135 if $Object.kind is l6747 else 0` points the corner
to the bottom right, where its row and its column meet, and gives the cross and
the T 0, which a group of scattered cells has as well. The cell where the row
and the column cross is no property of its own, because each kind has one such
cell and it would only repeat the kind. The other case, the second of those
statements, leaves a pattern of any other color no cell, so it is not drawn.
Both cases ask for `null` beside `unknown`, so a pattern whose implementation
leaves the color out is not drawn either. Each grid holds one pattern and shows
no relation between objects, so no population operation appears. The rules
create one property, `kind`, and give the same states in every order, with the
rules declared before or after the object. Native snapshots start with the
pair's `canvas_width` and `canvas_height`, and output snapshots are captured
with the pair's implementation followed by `Object[:]`. Input masks retain each
pair's full-size input canvas and output masks the complete output, each padded
with `0` outside its object; with one object per grid, each mask equals its
pair's grid, and merging them reproduces each pair's input and output.
`output_canvas` is `FIT` because each output is as large as its figure, whose
row and column reach all four edges. The object, the deciding property, the
rules, and the canvas mode were fixed from the training pairs before the test
pairs were read, and the same rules annotate them. The kinds are bare words, the
class has no default, and no rule throws, so the dataset's code holds no quote.

The dataset has no validation rule, because the rules assume nothing that a
correctly measured pattern can break: only its color counts, wherever it lies
and however many cells it has. On these grids, a rule that asks for a single
object would refuse only descriptions that give the right output, because the
pieces of a pattern share its color and all become the same figure in the same
place. Offline, the rules gave the right output for 3,500 random divisions of
the training grids into objects, 500 of each grid. They were also run on 406
descriptions of the seven training patterns with one thing wrong: a number, the
orientation, or the color, the width and the height swapped, one property left
out, a kind named, the canvas given as the box, or the pattern left out or
described twice. They refuse none, and 329 give the right output: the rules
replace every number and the orientation without reading them, and they decide
the kind themselves. The other 77 do not. Of these, 63 draw nothing: the 49 in a
color that stands for no figure, the 7 without a color, and the 7 that leave the
pattern out. The last 14, in the color of another figure, draw that figure. No
rule can notice a wrong color, because nothing else about a pattern goes with
it. `agentic` compares the numbers and the color with the object's cells and
refuses every wrong one, and its training checks find a pattern that is left out
or has no color. On the test input it lets a left-out color pass, which draws
nothing.

`dataset.d511f180.json` annotates the three original training pairs from
`data\training\d511f180.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.d511f180.json`, thirty region instances in
total, 9, 7, and 6 in the training pairs and 8 in the test pair. Every input and
output retains its original canvas, colors, and positions: 5 by 5, 3 by 3, and 3
by 3 in the training pairs and 4 by 4 in the test pair, and no grid has a zero
cell. Each input is a mosaic of six to nine colors that fills its canvas. In
each output two of the colors trade places: every color-5 cell turns to color 8,
every color-8 cell turns to color 5, and every other cell keeps its color, so 13
of 25, 3 of 9, and 5 of 9 cells change in the training pairs and 7 of 16 in the
test pair. The whole mosaic, the figure seen first, does not change as one: two
of its colors change and the others stay. As a single object it would keep its
position, its box, and its volume, and the trade could only be a note for
whoever draws it, or a change in a list of its colors, which the solver does not
measure. The objects are therefore the color regions that the mosaic is made of,
as in `dataset.b1948b0a.json`: each object is all the cells of one color,
whether or not they touch, listed in reading order of each color's first cell:
2, 1, 6, 7, 3, 2, 2, 1, and 1 cells of colors 2, 7, 8, 5, 6, 4, 3, 1, and 9 in
the first training pair; 1, 2, 1, 2, 1, 1, and 1 of colors 3, 5, 1, 4, 8, 2, and
9 in the second; 1, 3, 1, 1, 2, and 1 of colors 6, 5, 3, 7, 8, and 2 in the
third; and 5, 2, 2, 2, 2, 1, 1, and 1 of colors 8, 4, 5, 3, 7, 1, 9, and 6 in
the test pair. The class takes no `kind`: it takes `x`, `y`, `width`, `height`,
`orientation`, and `volume`, then `color` as its only descriptive scalar, with
no parts list, output color, or canvas size, as in
`x=0, y=0, width=5, height=4, orientation=0, volume=6, color=8` for the color-8
region of the first training input. The rules decide the kind from the region's
color, in the one statement that the paragraphs on kinds above show: `l3397` is
the region that is repainted and `l9389` the region that stays, as in
`dataset.b1948b0a.json`. Neither the size of a region nor its place could decide
it. In the second training pair the color-8 region is a single cell, as are the
regions of colors 3, 1, 2, and 9, which stay, and in the first and third the
boxes of colors 5 and 6 start at the same cell, though only color 5 changes. The
training pairs show all nine colors, each in at least two pairs, and seven of
them stay wherever they appear, so `$Object.color@first > 0` stands for all
seven. `if $Object.kind is l3397:` with the body
`$Object.color is [5, 8].find(partner => partner is not $Object.color@first)`
gives a repainted region the other of the two colors, as `dataset.0d3d703e.json`
does with its four pairs of colors. The region that stays needs no case, because
it keeps its color. A last case,
`if $Object.kind is not l3397 and $Object.kind is not l9389:` with the body
`$Object.volume is 0`, leaves any other object no cell, so it is not drawn. An
object in color 0, or with a word or a list for its color, is `unknown`. One
whose implementation leaves the color out has the kind `null`, which is why the
case does not ask for `is unknown`. No pair holds such an object. The training
pairs also fit a rule that reads the population, in which each of the two
regions takes the color of the other. It would name the two colors once instead
of twice, but it leaves a region without a color when the grid holds only one of
the two, while the pair of colors alone says what each region becomes. So each
region changes on its own, no population operation appears, and the states are
the same in every order of the rules and of the instances, with the rules
declared before or after them. The training pairs alone also fit reading each
edge-connected piece as an object, 16, 8, and 8 pieces, because the rules read
only a piece's color. The rules take each color as one region, the unit in which
the output changes, a choice fixed, like the rules, from the training pairs
before the test pair was read. The rules create one property, `kind`, and leave
`x`, `y`, `width`, `height`, `orientation`, and `volume` unchanged, since a
region keeps its cells when it is repainted, so an output state differs from its
input state in `kind` and, for a repainted region, in `color`. Native snapshots
start with the pair's `canvas_width` and `canvas_height`, and output snapshots
are captured with all of the same pair's implementations together, followed by
`Object[:]`. Input masks retain each pair's full-size input canvas and output
masks the complete output, each padded with `0` outside its region; merging them
reproduces each pair's input and output. `output_value.x` and `output_value.y`
record the region's origin, unchanged from its input. `output_canvas` is `EXACT`
because each output keeps its input's canvas; with no zero cell to crop, `FIT`
would frame the same grids. Orientation is the same in both states, because no
region is turned. It is 135 for the color-3 region of the first training pair
and the color-4 region of the second, two cells each on a diagonal that falls to
the right; 90 for the color-8 region of the third, two cells side by side; 45
for the color-7 region of the test pair, on a diagonal that rises to the right;
and 0 for every other region. The test pair follows the training pairs at the
same level and is annotated by the same rules. The kinds are bare words, the
class has no default, and no rule throws, so the dataset's code holds no quote.

The dataset has no validation rule, because the trade assumes nothing that a
correctly measured region can break: a piece of a region, a single cell of it,
and a region that fills its whole canvas all get their right color. What the
rules cannot notice is a wrong color, since every color from 1 to 9 has one of
the two kinds. `agentic` notices it before any rule runs, because it compares a
`color` given as a number with the colors of the object's cells. Offline, that
check refused all 176 wrong colors of the 22 training regions, all 22
descriptions of a whole training mosaic in one of its colors, and all 144 of two
regions as one object in one of their colors.

`dataset.d631b094.json` annotates the four original training pairs from
`data\training\d631b094.json`, in order, followed by its test pair, five
region instances in total, one per pair. Every input retains its original
3 by 3 canvas, colors, positions, and zero cells. Each input holds a single
nonzero color, and all cells of that color form one region, whether or not
they touch: 2, 3, 1, 4, and 5 cells per pair. Each output is a horizontal bar
of the region's color, one row high and as wide as the region's cell count,
giving the original 1 by 2, 1 by 3, 1 by 1, 1 by 4, and 1 by 5 outputs. The
class takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, `volume` and `color`. `width` and `height` are the column
and row counts of the region's bounding box, 1 to 3 each, and `volume` the
region's number of cells. Every implementation passes `kind=l9100`
for its region, as in
`oe6495176f8fb is Object(kind=l9100, x=0, y=1, width=2, height=2, orientation=135, volume=2, color=1)`,
so no instance takes the default.
One class-level `if`, `if $Object.kind is l9100:`, selects the regions of kind
`l9100`, and its statements
resize each region into its bar, with `width`
the cell count, as `$Object.width is $Object.volume` sets it, and `height` 1, and
move `x` and `y` to the output origin 0. The condition reads the live kind,
which never changes, because no rule assigns `kind`, so each region keeps its
input kind in its output, and the
statements share one block because separate `if` rules with the same
condition text replace each other, as
[Control Flow](../docs/README.md#8-control-flow) states, so separate guards
would keep only the last statement.
The bar's size is the object's own `width` and `height`, so the rules create
no property, and input and output states share the same keys. No rule reads
another object, so none needs to leave out regions of another kind. A region
of any other kind, such as the default `default` or an invented
kind such as `l5555`, is left unchanged: the condition selects no such region
and no other rule exists, so its output state equals its input state. Kinds
identify the geometry:
`l9100` is a single shape, as in `dataset.28bf18c6.json`, which each region
keeps as its bar's kind. Input masks
retain each pair's full-size, zero-padded 3 by 3
input canvas; output masks retain each pair's full-size output canvas.
`output_value.x` and `output_value.y` record the bar's nonzero bounding-box
origin, and `output_value.width`/`output_value.height` equal the bar's size.
`output_canvas` is `FIT` because each output is cropped to the bar.
Orientation follows each state's own shape, in degrees clockwise from north.
In the inputs, the first training region, two cells on a falling diagonal
from top left to bottom right, is a line without a head, 135; the second, a
three-cell chevron with its vertex on the left and both arms going right,
points left, 270; the single cell of the third is a point, 0; and the fourth
training region and the test region, neither a line, a corner, nor a chevron,
are 0. The guard's orientation
statement,
`$Object.orientation is 90 if $Object.width > 1 else 0`, a conditional expression of
[NUC 59](../docs/nuc-0059.md), sets each bar's orientation from the bar's own
`width`, which the width statement before it makes the cell count: the bars of
2, 3, 4, and 5 cells are horizontal lines, 90, and the one-cell bar of the
third training pair is a point, 0. The statement reads no input orientation, so it rewrites
`orientation` without an `@first` anchor. The test pair follows the training
pairs at the same level and is annotated by the same rules.

`dataset.d90796e8.json` annotates the three original training pairs from
`data\training\d90796e8.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.d90796e8.json`, 37 cell instances in total, 3,
8, and 11 in the training pairs and 15 in the test pair. Every input and output
retains its original canvas of 3 by 3, 7 by 6, 7 by 7, and 7 by 9, rows by
columns, its colors, positions, and zero cells. Each input shows scattered cells
in green, red, and gray, the colors 3, 2, and 5. In the output, a green and a
red cell that share a side have become one cyan cell, color 8, in the green
one's place, and every other cell stays.

The figures seen first are the cells and those pairs. A pair as one object would
fall short: its two cells do not fare alike, none of the numbers that the solver
measures tells which one is green, and in the third training pair a green cell
touches a gray one and both stay. So each object is one colored cell, whatever
it touches, and a pair is a relation between two of them, which the kind rule
above states. The objects are listed in reading order, the first as
`o0f5a299dda8f is Object(x=0, y=0, width=1, height=1, orientation=0, volume=1, color=3)`.
`$Object.color is 8` repaints the green cell of a pair, and
`$Object.volume is 0` leaves the red one no cell, so its output mask is empty.
The rules create only `kind`. Masks and snapshots are made as in
`dataset.62c24649.json`, `output_canvas` is `EXACT`, and orientation is 0 in
both states.

The training pairs show six such pairs, side by side and one above the other,
with either color first, and a red and a green cell that touch only at a corner,
which stay. Of 714,420 readings that were tried, 72 give all three outputs. They
agree on all this and differ only in what no training pair shows: two cells of
one color side by side, red beside gray, the other diagonal, and a gap of one
cell. The rules leave such cells as they are, because nothing shows that they
react. In a row of red, green, and red, one cyan cell remains, and in one of
green, red, and green, two.

The validation rule asks for a single cell, because the distance is measured
from the corners of two objects, which say where they lie only then. Its message
is the dataset's only quote. Offline, it refused all 521 divisions of the
training grids with a larger object that were tried; without it, 517 of them
gave a wrong output. Of 500 wrong descriptions of the cells it refused 90, and
182 still gave the right output. `agentic` notices 220 of the other 228 by
measuring the cells; the last 8 leave out a color. The rules give the same
states in any order. They were fixed from the training pairs before the test
pair was read, and they annotate it unchanged.

`dataset.dae9d2b5.json` annotates the five exact original training pairs from
`data\training\dae9d2b5.json`, in order, followed by its two test pairs at the
same level, in the single canonical `dataset\dataset.dae9d2b5.json`,
fourteen whole panel-figure instances in total, two per pair.
Every training input retains its original 3 by 6 canvas and every
training output its original 3 by 3 canvas; the test pairs also retain their
exact source grids, and every pair keeps its colors, positions, and zero cells.
Each input shows two equal-width panels side by side, a
color-4 figure on the left and a color-3 figure on the right; each object is
the whole occupied figure of one panel, including disconnected pieces, and
zero cells are background. Each output overlays the panels at matching panel
coordinates and paints their union color 6, retaining a cell when either or
both figures occupy it. Registration follows the canvas, not the figures'
tight crops: their empty rows and columns remain aligned. The class takes
the optional `kind` first, then `x`, `y`, `width`, `height`, `orientation`,
and `volume`, the number of the figure's cells, with no color, panel index,
cell list, or canvas-size parameter. Every implementation passes its figure's
kind as a bare word, `kind=l9100` for every figure, so no
instance takes the default. The class, the rules, and the
implementations write every assignment with `is`, as the other datasets do: a
bare kind reads as its own text only inside the value of an `is` assignment,
as the item words of [NUC 95](../docs/nuc-0095.md), so an implementation
written with `=` that passes `kind=l9100` raises
`ReferenceError: l9100 is not defined`, while the `is` spelling builds the
same syntax tree and gives the same states. Training figure
boxes are 2 or 3 columns wide and 2 or 3 rows tall, and translation and
recoloring leave each figure's own `width` and `height` unchanged. Both
class-level rules select the panel figures by their kind with the comparison
`is` of [NUC 86](../docs/nuc-0086.md), so an object of any other kind is left
alone. One conditional rule,
`if $Object.kind is l9100 and $Object.x@first >= canvas_width / 2:`, moves only a
right-panel figure with `$Object.x is $Object.x@first - canvas_width / 2`; `is`
binds more tightly than `and`, and the `@first` anchor reads the figure's input
origin without cumulative movement. The other rule, `if $Object.kind is l9100:`,
introduces only `fill_color`, absent from input states, as
`$Object.fill_color is 6`, the common color of every occupied output cell. Their
conditions differ, so both rules stand: separate `if` rules with the same
condition replace each other, and the move joins the kind test to its own
condition with `and` rather than a nested `if`. No rule changes `kind`, so the
conditions read it without an `@first` anchor. The rules leave `y`, size,
orientation, and kind unchanged and need no population query: the canvas
determines registration, while identically colored masks compose the union
regardless of their order. The rules give the same states in reverse order, in
either instance order, and when they are declared after the instances. Native
snapshots start with the pair's input `canvas_width` and `canvas_height`.
For each input state, run the class and one implementation. For output states,
run the class, all declarations and both implementations, then `Object[:]`.
The kind `l9100` is a single shape, as in `dataset.28bf18c6.json`, in both
states. Other kinds, including `default` when an implementation leaves out
`kind`, are left alone. No pair uses the default.
Both instance masks retain their respective pair's complete canvas and
pad every other cell with `0`; merging the input masks and the overlapping
output masks reproduces every pair. Each output state's position equals its
mask's nonzero bounding-box origin.
`output_canvas` is `FIT`, because each training output is the union's tight
crop rather than the larger two-panel input canvas. The two training corners
point northwest, at 315, and the other training figures take 0; every figure
keeps its orientation because none turns. The seven pairs keep
the older instance fields `input_x`, `output_x`, `input_y`, `output_y`,
`input_orientation`, and `output_orientation`, which most datasets leave out.
The test pairs use these same training-derived declarations without revision.

The declarations open with the validation rule
`if $Object.width > canvas_width / 2:`, which holds every panel figure to the
width of one panel, half the canvas: the rule below moves a figure of the right
panel onto the left one by its left edge, which keeps the figure whole only
when it lies within a panel. A wider figure triggers
`throw 'Figure {{$Object.id}} is wider than half of the canvas'`.
No rule changes `width`, so the condition reads it live.

`dataset.db3e9e38.json` annotates the two original training pairs from
`data\training\db3e9e38.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.db3e9e38.json`, three line instances in total,
one per pair. Every input and output retains its original canvas, 5 by 7, 7 by
8, and 9 by 9, rows by columns, cell for cell. Each input shows one upright line
of color 7 that hangs from the top edge. In the output it is the axis of a
striped triangle with its tip at the bottom: on both sides further columns hang
from the same row, each one cell shorter than its neighbor nearer the line, in
color 8 and color 7 in turn, until no cell is left or the grid ends.

The training pairs settle this for a line like theirs. Of 27,648 ways to set
columns beside it, eight give both outputs. They differ only in what no training
pair shows: whether the columns begin at the line's upper end or at the top edge
of the grid, whether 7 is a fixed color or the line's own, and whether 8 is a
fixed color or the one after the line's. The rules take the line's upper end,
its own color, and a fixed 8. Both pairs would also allow a limit of four
columns on each side, because no training line is taller than five cells.

Each object is the whole line, the only figure in the input, so nothing finer is
needed. But its figure is no rectangle, and 7,147 figures of seven columns that
hang from one row share the box and the volume of the second output. So the
rules list the columns, and the box and the volume follow from the list:

```nuc
$Object.columns is (0..<canvas_width).map(x => ({x: x, height: $Object.height - Math.abs(x - $Object.x@first), color: $Object.color if (x - $Object.x@first) % 2 is 0 else 8})).filter(column => column.height > 0)
$Object.x is $Object.columns.min(column => column.x)
$Object.width is $Object.columns.length
$Object.volume is $Object.columns.sum(column => column.height)
```

The first statement holds the whole transformation: a column's distance from the
line says how much shorter it is and which of the two colors it has. The range
of the grid's columns cuts the figure off at the sides, and the filter leaves
out columns without a cell. `y` and `height` stay, because the line is the
tallest column, and `orientation` stays 0, because the figure, like the
staircase of `dataset.bbc9ae5d.json`, is neither a line nor a corner nor a
chevron. The class, with the line's `color`, is that of `dataset.d511f180.json`,
and the last case that of `dataset.a3df8b1e.json`. The rules create `kind` and
`columns`, and give the same states in every order. They were fixed from the
training pairs before the test pair was read, and they annotate it unchanged.
`output_canvas` is `EXACT`.

The validation rule,
`if not exactly 1 line in Object: line.x@first is $Object.x@first:`, asks for a
column of its own for each object, because all heights count from the whole
line. Its message, that of `dataset.1e0a9b12.json`, is the dataset's only quote.
Of the 67 ways to divide the training lines into objects, it refuses all but the
two whole lines. Without it, 59 gave a wrong output. Offline, the rules refused
11 of 549 wrong descriptions, 50 still gave the right output, and `agentic`
notices the other 488, of which 333 drew nothing. The solver's synthesized
copies turn the line on its side, and no pair shows at which end of such a line
the columns would begin. So the copies stay `unknown` and are not drawn.

`dataset.dc1df850.json` annotates the three original training pairs from
`data\training\dc1df850.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.dc1df850.json`, fourteen cell instances in
total, 3, 4, and 1 in the training pairs and 6 in the test pair. Every input and
output retains its original canvas of 5 by 5, 8 by 8, 4 by 5, and 10 by 10, rows
by columns, cell for cell. Each input shows a few single cells. In the output,
every cell of color 2 has a ring of color 1, the eight cells that touch it on a
side or at a corner, and every other cell stays. The ring ends at the edge of
the grid: in the first two training pairs a cell of color 2 lies in a corner,
and its ring is three cells.

What the training pairs settle is the ring. Of 147,456 readings that were tried,
12 give all three outputs, and all of them agree on its eight cells, cut off at
the edge. They differ in how they find the cells that get one, by color 2, by
the lowest or the most frequent color, or by the color of the first cell, and in
how they name the color of the ring, as 1, as one less than the cell's, or as
the lowest color that the grid does not have. The rules name both colors as
every pair shows them, 2 and 1.

The figures seen first are the cells, and a ring is what the output adds to some
of them. So each object is one colored cell, and nothing finer is needed. The
class is that of `dataset.77fdfe62.json`, the masks and snapshots are as in
`dataset.46442a0e.json`, and `output_canvas` is `EXACT`. The first object is
`o2b6acc193f5f is Object(x=0, y=0, width=1, height=1, orientation=0, volume=1, color=2)`.
One `if $Object.kind is l7544:` turns a cell of color 2 into that cell and its
ring:

```nuc
$Object.center is [$Object.x@first, $Object.y@first]
$Object.rim_color is 1
$Object.x is max of [0, $Object.x@first - 1]
$Object.y is max of [0, $Object.y@first - 1]
$Object.width is min of [canvas_width, $Object.x@first + 2] - $Object.x
$Object.height is min of [canvas_height, $Object.y@first + 2] - $Object.y
$Object.volume is $Object.width * $Object.height
```

The box now holds the ring as well, cut off at the edges of the grid, so
`center` says where the cell itself is, counted from the corner of the grid as
`x` and `y` are. `rim_color`, the name that `dataset.curve.json` gives the color
of the cells around its point, is the color of all other cells of the box: nine
cells in all, six at an edge of the grid, and four in its corner. The rules
create `kind` and, for the cells of color 2 alone, `center` and `rim_color`, and
give the same states in every order. They were fixed from the training pairs
before the test pair was read, and they annotate it unchanged.

The validation rule refuses an object of more than one cell, because the rules
lay the ring around its corner, which is the cell itself only when there is one.
Its message is the dataset's only quote. Offline, it refused 18 of the 21
divisions of the training grids into objects, and the other three, one object
for each cell, gave the right output. Of 775 descriptions with one thing wrong
the rules refused 137, and 279 still gave the right output. `agentic` notices
346 of the other 359 on any input, and 10 more on a training input, whose output
it can compare, but not the 3 that add a `rim_color` to a cell that stays. The
solver's synthesized copies of all three training pairs validate, with a whole
ring where a copy moves a cell away from the edge and one that is cut off where
it moves a cell to it.

`dataset.e179c5f4.json` annotates the three original training pairs from
`data\training\e179c5f4.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.e179c5f4.json`, four point instances in total,
one per pair. Every input and output retains its original canvas of 10 rows and
2, 3, 4, and 5 columns, cell for cell. The inputs are those of
`dataset.a3df8b1e.json`, a single cell in the lower left corner, and the same
line climbs from it to the top of the grid. But here no cell of an output stays
empty: the line lies on a ground of color 8 that fills the grid.

The training pairs settle this. Of 508,032 ways to combine a line with a ground,
24 give all three outputs. They are the eight lines that `dataset.a3df8b1e.json`
leaves open, each with one of three grounds: the grid, the rows that the line
crosses, or the line's box, the same cells in every training pair. The rules
fill the grid, because no output has an empty cell.

Each object is the point, the only figure in the input, and it becomes the whole
picture, the line with its ground, so nothing finer is needed. The ground could
be an object of its own. But like the object of `dataset.6f8cd79b.json` it would
have no cell in the input, which `agentic` refuses, and it would take a second
kind and a count of the cells that the line leaves. The class, the masks, and
the snapshots are as in `dataset.46442a0e.json`. One `if $Object.kind is l7544:`
gives the picture its line, with the statements for `round_trip` and `columns`
of `dataset.a3df8b1e.json`, word for word, and then its ground and its box:

```nuc
$Object.ground_color is 8
$Object.x is 0
$Object.y is 0
$Object.width is canvas_width
$Object.height is canvas_height
$Object.volume is $Object.width * $Object.height
```

`ground_color` is the color of every cell that `columns` does not name. It has a
name of its own because `fill_color` in other datasets, such as
`dataset.1b2d62fb.json`, is the color of every cell that an object draws.
`$Object.x is 0` moves no training point. But the solver's synthesized copies
lie in the second column, and their pictures start in the first one as well.
`orientation` stays 0, because a picture points nowhere. The last case and
`output_canvas`, `EXACT`, are as in `dataset.a3df8b1e.json`. The rules create
`kind`, `round_trip`, `columns`, and `ground_color`. They were fixed from the
training pairs before the test pair was read, and they annotate it unchanged.
But `dataset.a3df8b1e.json`, read as a reference before that, shows the same
test input and line. No choice above depends on it, since all 24 readings give
the test output.

The dataset has no validation rule, because each point gets its picture on its
own. Of two points in one grid, which no pair shows, only the later picture
would be seen. Offline, `agentic` refused 243 of 288 descriptions of the
training points with one thing wrong, and the other 45 still gave the right
output. But without `x` a state holds no columns, and without the volume no
kind, so for these six the drawing is a guess, and a wrong guess can pass. Of a
picture that no learned pair shows, `agentic` measures only the box and the
volume. It noticed a single empty cell, but not a line drawn upside down,
mirrored, or not at all. That is why the rules list the line's columns.

`dataset.e9afcf9a.json` annotates the two original training pairs from
`data\training\e9afcf9a.json`, in order, followed by its test pair, six bar
instances in total, two per pair.
Every input and output retains its original 2 by 6 canvas, 2 rows of 6
columns, with its colors and positions, and no grid has a zero cell.
Each input is two horizontal bars, one on top of the other,
each 6 cells of one color, one row tall and as wide as the canvas: color 3
over color 9 and 4 over 8 in the training pairs, and 6 over 2 in the test
pair. Each object is one bar, the figure seen first, listed from
top to bottom. Each output weaves the two bars into a checkerboard
of their two
colors that fills the canvas: each bar keeps its cells in its own row in every
other column, starting with the left column, and moves its cells in the
columns between them into the other bar's row, so the two colors alternate
along every row and down every column, and the top-left cell keeps the top
bar's color. Each bar therefore becomes one color of the checkerboard, the
cells whose row plus column has the parity of the bar's own row, even for the
top bar and odd for the bottom bar, and keeps its color and its 6 cells. The
training pairs alone also fit reading the whole grid as one two-color mosaic
that becomes a checkerboard, and as six columns, every other one turned upside
down; the rules take the two bars instead, the figures seen first, each of
which keeps its color and cell count while its cells move, and the columns
would be finer objects than the bars, choices fixed from the training pairs
before the test pair was read. The class takes the optional `kind` first, then
`x`, `y`, `width`, `height`, `orientation`, and `volume`, in that order, where
`width` and `height` are the column and row counts of the bar's box, the
nonzero bounding box of its input mask, and `volume` the number of its nonzero
cells, 6, 1, and 6 for every bar. It takes no descriptive
property, with no color, parts list, or canvas size, because the rules need
none: the bar's color travels in its masks, and its share of
the checkerboard follows from its row. Each implementation passes
`kind=l3058` first and `width=6, height=1` right after `y`, such as
`kind=l3058, x=0, y=1, width=6, height=1, orientation=90, volume=6` for the
bottom bar of the first training input. One class-level conditional,
`if $Object.kind is l3058:`, selects the bars by their kind with the
comparison `is` of [NUC 86](../docs/nuc-0086.md), so an object of any other
kind is left alone, and its body holds four rules that turn every bar into its
share of the checkerboard. The condition reads the live kind, which never
changes, because no rule assigns `kind`, so each bar keeps its input kind in
its output. The four rules share one body
because
separate `if` rules with the same condition replace each other: four of them
would leave only the last, which moves `y` alone.
`$Object.orientation is 0` marks the share as a pattern that points no way, and
`$Object.parity is $Object.y@first % 2` introduces `parity`, which is absent before
the rules run: the parity of the bar's input row, 0 for the top bar and 1 for
the bottom bar, and so of row plus column on every cell the bar fills,
anchored with `@first` because another rule moves `y`.
`$Object.height is canvas_height` grows the bar from one row to the canvas's two,
reading the canvas's height from the solver's `canvas_height`, as
`dataset.a85d4709.json` reads `canvas_width`, and `$Object.y is 0` moves its box
to the top row, which changes `y` for every bottom bar. The rules leave `x`
and `width` unchanged, because the checkerboard spans the bars' six columns.
Each bar's share depends only on its own row and
the canvas, so no population operation appears: the two shares interlock
because the bars lie in rows of different parity, not because a rule compares
them. The two bars fill the canvas in every pair, so the training
pairs alone also fit a checkerboard over only the rows the bars cover; the
rules cover the
canvas instead, a choice fixed from the training pairs before the test pair
was read. The four rules read only constants, the canvas, and the fixed
`@first` anchor of `y`, so they give the same states in reverse order, in
either instance order, and when the conditional is declared after the
instances. They create no other property, so each output state adds only
`parity` to its input state's keys, keeps its input kind, its `orientation`
becomes 0, its `height` turns 2, and its `y` turns 0. Native
snapshots start with the pair's
`canvas_width` and `canvas_height`, and output snapshots are captured with all
of the same pair's implementations together, followed by `Object[:]`. Kinds
identify the geometry: `l3058` is a horizontal bar, as in
`dataset.25d8a9c8.json`, which each bar keeps as the kind of its share of the
checkerboard, the cells of its box whose row plus column, counted from the
canvas's top-left corner, has the parity `parity`, so they alternate along
each row and down each column. A kind that no rule
names, such as the default `default` of an implementation that leaves out
`kind`, or an invented one, is left alone; the default applies
to no pair. Input masks retain each pair's
full-size 2 by 6 input canvas and output masks the complete 2 by 6 output, each
padded with `0` outside its bar or its share of the checkerboard; merging them
reproduces each pair's input and output. Each
share's output mask has its nonzero bounding-box origin at 0 and 0, equal to
`output_value.x`/`output_value.y`, and
`output_value.width`/`output_value.height`, 6 and 2, equal its size, the whole
canvas. `output_canvas` is `EXACT` because each output keeps its input's
2 by 6 canvas; with no zero cell in any output, `FIT` would frame the same
grids. Orientation is 90 in every input state,
because each bar is a straight horizontal line without a head, and 0 in every
output state, because each share of the checkerboard is a two-row
pattern that points no way. The two
shares of a pair are mirror images of each other, but no turn carries one onto
the other, since a half turn leaves each of them unchanged and a quarter turn
stands it upright, so `parity`, not `orientation`, tells them apart. The
test pair follows the training pairs at the same level and is annotated by the
same rules.

`dataset.ea786f4a.json` annotates the three original training pairs from
`data\training\ea786f4a.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.ea786f4a.json`, four plate instances in total,
one per pair. Every input and output retains its original canvas of 3 by 3, 5 by
5, 7 by 7, and 11 by 11, its colors, positions, and zero cells. Each object is
the figure seen first, the whole grid: a full plate of 8, 24, 48, and 120 cells
in one color with a single hole in its center. In the output, the hole has
opened along both diagonals up to the corners, which leaves 4, 16, 36, and 100
cells.

The hole has no cell, so it is a property of the plate, and nothing finer than
the plate is needed. After the six standard properties the class takes `holes`,
the places of the empty cells of the plate's box, as in `dataset.f9012d9b.json`.
The first plate is
`oafafd7bd1159 is Object(x=0, y=0, width=3, height=3, orientation=0, volume=8, holes=[[1, 1]])`.
The one case lists every cell of the box that lies as many columns as rows from
the hole, and `volume` becomes what the list leaves of the box:

```nuc
$Object.holes is (those row in $Object.y..<$Object.y + $Object.height, column in $Object.x..<$Object.x + $Object.width: any hole in $Object.holes@first: Math.abs(column - hole[0]) is Math.abs(row - hole[1])).map(cell => [cell.column, cell.row])
```

So both states describe the plate alike, as a box that is full but for its
`holes`, and whoever draws the output needs only its state and the plate's
color. The rules create only `kind`. Masks and native snapshots are made as in
`dataset.62c24649.json`, `output_canvas` is `EXACT`, and orientation is 0 in
both states.

In every pair the plate is square, fills its grid, and has its hole in the
center, so the pairs do not tell the diagonals through the hole from those of
the plate, nor the plate's edge from the grid's as the end of a cut. The rules
cut through the hole, up to the plate's edge, because that needs neither a
square nor a central hole: on all 729 plates of 2 to 7 rows and columns with one
hole anywhere, the hole lies where the cuts cross, and the box stays as it is.
Diagonals from the top corners would miss the hole on 490 of them.

The validation rule, `if $Object.kind is not l9100:`, asks for a full box with
one hole, which a part of a plate rarely is. It refuses a second hole too, whose
cuts could take a whole edge off the plate and so shrink its box. Its message is
the dataset's only quote. The rules give the same states in any order. They were
fixed from the training pairs before the test pair was read, and they annotate
it unchanged. Offline, they refused 543 of 548 divisions of the training grids;
the others are the three whole plates and two tilings with corners of three
cells, each a small plate with a hole. Of 434 wrong descriptions they refused
264, and 39 still gave the right output. `agentic` notices 27 of the others by
measuring the cells, but not the last 104, which give the hole another place or
another form.

`dataset.ed36ccf7.json` annotates the four original training pairs from
`data\training\ed36ccf7.json`, in order, followed by its test pair, five
pattern instances in total, one per pair. Every input and output retains its
original 3 by 3 canvas, colors, positions, and zero cells. Each input holds one
pattern of a single color on a background of zero cells: 7 cells of color 9,
5 of color 6, 5 of color 9, and 5 of color 2 in the training pairs, and 3 of
color 5 in the test pair. Each object is that whole pattern, the figure seen
first, whether or not its cells touch: the second training pattern is two
bars, the fourth a lone corner cell and a hook of four cells, and the test
pattern a single cell that touches a two-cell bar only at a corner. Each
output turns the whole grid a quarter turn counterclockwise, so the
cell in row r and
column c moves to row 2 - c and column r: the right column becomes the top row,
the top row becomes the left column, read from the bottom up, and every color
keeps its cell count. The counterclockwise quarter turn is the only one of the
square's eight turns and mirrors, the identity included, that reproduces every
training pair: the third training pattern, an L symmetric across its main
diagonal, also fits a top-bottom mirror, but the other three pairs fit only
the quarter turn. The pattern turns as one, so each grid holds one object; the
same rules would turn each separate piece as well. The class takes the
optional `kind` first, then `x`, `y`, `width`, `height`, `orientation`, and
`volume`, with no color, parts list, canvas size, or matrix of cells: the
pattern's cells travel in its masks, its turn is its orientation, and the
rules read the canvas's width from the solver's `canvas_width`. `width` and
`height` are the column and row counts of the pattern's box, the nonzero
bounding box of its input mask, 3 and 3 for every training pattern and 3 and
2 for the test pattern, and `volume` is the number of the pattern's cells; each
implementation passes `width` and `height` right after `y`,
such as `width=3, height=3` for the first training input. Every implementation
passes its pattern's kind as a bare word, `kind=l9100`, so no instance takes
the default. Every training pattern's box spans its canvas, 3 by 3 from
the origin, 0 and 0, before and after the turn, so the training pairs
alone also fit turning the pattern in
place, with `orientation` alone, as `dataset.3c9b0459.json` states its half
turn. The rules turn it about the canvas center instead, as
`dataset.6150a2bd.json` turns its block a half turn, a choice fixed from the
training pairs before the test pair was read: unlike the mosaics of
`dataset.3c9b0459.json` and `dataset.74dd1130.json`, which have no zero cell
and always fill their canvases, these patterns lie on a background, so their
boxes need not span the canvas, and a turn of the whole grid carries a box
that does not span it to a new place. One class-level conditional,
`if $Object.kind is l9100:`, selects the patterns by their kind with the
comparison `is` of [NUC 86](../docs/nuc-0086.md), so an object of any other
kind is left alone, and its body holds three rules that read the pattern's
input state with `@first` anchors; no rule changes `kind`, so the condition
reads it without one. The three rules share one body because separate `if`
rules with the same condition replace each other: three of them would leave
only the last, which moves `y` alone.
`($Object.orientation@first + 270) % 360` gives `orientation`, because a
counterclockwise quarter turn is 270 degrees clockwise, as
`dataset.6150a2bd.json` adds 180 for its half turn. `$Object.y@first` gives `x`,
because the box's top row becomes the turned box's left column.
`canvas_width - $Object.x@first - $Object.width@first` gives `y`, because the box's
right column becomes the turned box's top row, as far below the top edge as
the box was left of the right edge; the box's height is not needed. The rules
leave `width` and `height` unchanged, because a quarter turn changes the
pattern's orientation, not its size: they remain the column and row counts of
the pattern's own box, and the 270 degrees that the turn adds to `orientation`
say that the turned box is `height` columns wide and `width` rows tall. The
test pattern's box
starts one row down and is 3 columns wide and 2 rows tall; the turn carries it
to a box 2 columns wide and 3 rows tall that starts one column right, which
the turn in place, keeping the input origin, would not reproduce, while its
output state keeps `width` 3 and `height` 2. The `x` and `y` rules each read
the other coordinate's first value. As separate class-level rules they would
form a class cycle made only of fixed anchors: [NUC 55](../docs/nuc-0055.md)
exempts only a rule's own fixed anchor from the circular-dependency check, so
the runtime rejected such a cycle with `TypeError("Circular Dependency")` until
[NUC 85](../docs/nuc-0085.md), Fixed Cross-Property Class Anchors, accepted
every class cycle whose reads are all fixed anchors of the same instance. The
conditional's body runs its rules in order, so there the anchors also keep the
turn exact: with live reads, the `y` rule would read the `x` that the rule
before it has just set. Those anchors stay tracked, so the rules read plain
`@first` anchors and need no `.value` snapshot, and they give the same states
in reverse order and whether the conditional is declared before or after the
instances. Each
training grid holds a single pattern and shows no relation between objects,
so no population operation appears. The rules create no property, so input
and output states share the same keys; they differ only in `orientation` in
the training pairs, and also in `x` and `y` in the test pair. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with the pair's implementation followed by `Object[:]`.
The kind `l9100` is a single shape, as in `dataset.28bf18c6.json`,
`dataset.3c9b0459.json`, and `dataset.6150a2bd.json`, in both states. A kind
that no rule names, such as the default `default` of an implementation that
leaves out `kind`, or an invented one, is left alone; the
default applies to no pair. Input
masks retain each pair's full-size 3 by 3 input canvas and output masks the
complete 3 by 3 output, with zero cells padded `0`; with one pattern per grid,
each mask equals its pair's grid, and merging them reproduces each pair's
input and output. Each output mask's nonzero bounding-box origin, 0 and 0 in
the training pairs and 1 and 0 in the test pair, equals
`output_value.x`/`output_value.y`.
`output_canvas` is `EXACT` because each output keeps its input's 3 by 3
canvas, as a turn of the whole square grid does; every training output's
pattern spans its canvas, so `FIT` would frame the same training grids, but
it would crop the empty left column of the test output. Orientation is each
pattern's direction, and the quarter turn adds 270 to it. The third training
pattern is a corner, whose full bottom row and right column meet at the
bottom-right vertex of its box, so it points 135 in its input state and 45 in
its output state, where its top row and right column meet at the top-right
vertex. Every other pattern is neither a line, a corner, nor a chevron, so it
is 0 in its input state and 270 in its output state. The test pair follows the
training pairs at the same level and is annotated by the same rules.

`dataset.f25ffba3.json` annotates the two original training pairs from
`data\training\f25ffba3.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.f25ffba3.json`, three picture instances in
total, one per pair. Every input and output retains its original canvas of 10
rows and 4 columns, cell for cell. Each input shows one picture of three or four
colors that reaches all four edges of the grid's lower half, with 12 and 11
cells in the training pairs and 14 in the test pair. Above it the grid is empty.
In the output the picture stays, and the upper half shows its mirror image, so
the grid reads the same from the bottom up as from the top down.

The training pairs settle this. Of 100,000 ways to fill the rows of the upper
half with rows of the picture, as they are or reversed, four give the first
output, four the second, and only this one both. The pairs leave open what the
mirror line is, because the middle of the grid is also every picture's top edge.
The rules take the middle, as `dataset.8be77c9e.json` takes an edge of the grid,
because that mirrors every part of a picture to its place. Offline, all 498
other divisions of the training pictures that were tried gave the right output,
and over each object's own top edge none did.

Each object is that whole picture, the figure seen first, and since it is
mirrored as one, no finer object is needed. The class, the masks, the snapshots,
and the kind `l9100`, a single shape, are as in `dataset.46442a0e.json`. One
`if $Object.kind is l9100:` makes the picture and its mirror image one figure:

```nuc
$Object.mirror_direction is up
$Object.y is canvas_height - $Object.y@first - $Object.height@first
$Object.height is canvas_height - 2 * $Object.y
$Object.orientation is 0
$Object.volume is 2 * $Object.volume@first
```

The direction, as in `dataset.4c4377d9.json`, tells a mirror image from a second
copy, which would have the same box and volume. The figure starts where the
mirror image of the picture's last row lies. It leaves as many rows free below
as above, so the height follows from the new `y` and has to come after it.
`orientation` is 0 in both states of every pair. It is stated, as in
`dataset.7fe24cdd.json`, because a picture with empty cells can be a line or a
corner, which points somewhere, but none does together with its mirror image.
The last case, `if $Object.kind is unknown:`, leaves an unknown object no cell.
`output_canvas` is `EXACT`. The rules create `kind` and `mirror_direction`. They
were fixed from the training pairs before the test pair was read, and they
annotate it unchanged.

The dataset has no validation rule, because its kind already asks for all that
the rules need. Offline, `agentic` refused 126 of 150 descriptions of the
training pictures with one thing wrong, and the other 24 still gave the right
output. With an `else` instead of the last case, the two that leave out `y`
would pass and draw nothing, because their kind is `null` and not `unknown`. The
solver's synthesized copies lie in the lower half of a grid of 11 rows, so they
are mirrored upwards too, with an empty row in the middle.

`dataset.f2829549.json` annotates the five original training pairs from
`data\training\f2829549.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.f2829549.json`, eighteen instances in total,
three per pair. Every input retains its original 4 by 7 canvas, 4 rows of 7
columns, and every output its original 4 by 3 canvas, with their colors,
positions, and zero cells. Each input shows two 4 by 3 panels on either side of
a color-1 wall, the canvas's middle column, with a color-7 figure in the left
panel and a color-5 figure in the right one. Each output is one panel: it lays
the right panel over the left one and paints color 3 every cell that both
figures leave empty, while every other cell is 0. The training pairs settle how
the panels meet: sliding the right panel onto the left one gives all five
outputs, folding it over the wall gives only the fourth, and a top-bottom mirror
or a half turn gives none. That is how the grid reads as a whole, and the rules
say just that. Two simpler forms of it fall short. The formulation of
`dataset.dae9d2b5.json`, which slides one figure onto the other and lets the
solver merge their masks, only adds cells, so it gives the union of the two
figures and never the cells that neither covers. The whole grid as a single
object that lists all of its empty cells gives every training output, by keeping
the holes that have another hole one panel and the wall further right. But that
list is the whole grid once more, the rule states no relation between objects,
and any object whose cells and holes fill the canvas passes for the grid: every
one of 2,500 random divisions of the training grids drew a wrong picture. The
objects are therefore the two figures and the wall, listed from left to right,
each figure with all the cells of its color, whether or not they touch. The
class takes no `kind`. It takes `x`, `y`, `width`, `height`, `orientation`, and
`volume`, then `holes` as its only descriptive property, as in
`dataset.fafffa47.json`, whose two panels lie one above the other without a
wall: the `[column, row]` places of the cells that a figure leaves empty in its
panel, counted from the panel's top-left corner, in reading order. The wall
leaves no cell of its column empty, so its list is empty. The class takes no
color, panel, or canvas size, and no property names the wall, as in
`o2e2d8fef26a8 is Object(x=4, y=0, width=3, height=4, orientation=0, volume=7, holes=[[2, 0], [0, 2], [1, 2], [2, 2], [1, 3]])`
for the right figure of the fourth training pair and
`o54995a5b9cd6 is Object(x=3, y=0, width=1, height=4, orientation=0, volume=4, holes=[])`
for the wall beside it. The rules decide the kind from the volume, the holes,
and the width, in the one statement that the paragraphs on kinds above show:
`l9100`, a single shape as in `dataset.fafffa47.json`, is a figure, and `l8001`,
a line as in `dataset.9dfd6313.json`, is the wall. One case,
`if $Object.kind is l9100:`, turns each figure into the empty space that both
share. It introduces `points` as
`$Object.holes.filter(hole => all figure in Object.filter(other => other.kind is l9100): figure.holes.includes(hole))`,
the holes that every figure has, as `dataset.fafffa47.json` does. The filter
leaves out the wall, whose empty list would leave no hole shared. The case
introduces `fill_color` as 3, sets `x`, `y`, `width`, and `height` to the
bounding box of `points`, and `volume` to their number. It tells neither figure
from the other, because both play the same part: their output states differ only
in `id` and `holes`, and they share one output mask. The other case,
`if $Object.kind is not l9100:` with the body `$Object.volume is 0`, leaves
every other object no cell, so neither the wall nor an `unknown` object is
drawn. The rules create three properties, `kind`, `points`, and `fill_color`,
leave `holes` unchanged, and give the same states in every order of the rules
and of the objects, with the rules declared before or after them. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with all of the same pair's implementations together,
followed by `Object[:]`. Input masks retain each pair's full-size input canvas
and output masks the complete output, each padded with `0` outside the figure,
the wall, or the shared space. The wall's output mask is empty, and merging the
masks reproduces each pair's input and output. The wall's box is 4 by 1, rows by
columns, at `x` 3 in every pair. In the training pairs the left figures' boxes
are 2 by 2, 4 by 3, 4 by 2, 3 by 3, and 4 by 3, the right figures' 4 by 3, 4 by
2, 3 by 3, 4 by 3, and 4 by 3, and the shared spaces have 5, 5, 4, 3, and 2
cells. `output_canvas` is `FIT`, because each output is one panel, smaller than
the input canvas that `EXACT` keeps. `FIT` crops the composed canvas to the
shared space, though, which reaches all four edges of the panel in no pair, so
neither mode frames these outputs, as in `dataset.0520fde7.json`. The solver
places every output crop at its output position, so the left three columns of
its composed canvas equal every output. Orientation is the direction each object
points: 315 for the left figure of the first training pair, a corner with its
vertex at the top left, and 0 for every other object, since the wall is a
vertical line without a head and the other figures are neither lines, corners,
nor chevrons. The shared space has another shape than the figure it replaces, so
`$Object.orientation is 0` drops that direction. The rules derive none for the
shared space itself, although the shape convention would read its three cells in
the fourth training pair as a chevron that points down, 180, and its two in the
fifth as a line that rises to the right, 45. The objects, the deciding
properties, the rules, and the canvas mode were fixed from the training pairs
before the test pair was read, and the same rules annotate it. The kinds are
bare words and the class has no default, so the message of the validation rule
is the dataset's only quote.

The validation rule
`if $Object.kind is not l9100 and $Object.kind is not l8001 and any other in Object: other.kind is not unknown:`
follows the rule that decides the kind and requires every object to be the wall,
or a figure whose cells and holes fill a panel. Only the holes of the figures
are compared, so an object that is neither would drop out unnoticed and leave
the holes of the other figure as the output. It triggers
`throw 'Object {{$Object.id}} must be the wall or fill a panel together with its holes'`.
The rule names both kinds instead of asking for `is unknown` because an object
whose implementation leaves the holes out has the kind `null`. Its last
condition asks for an object whose kind is known, so that it refuses nothing
where no object fits the canvas. That spares the solver's synthesized copies:
the cells and the holes of a turned figure still fill its old panel, but the
panels of the larger canvas are larger, so every copy stays `unknown` and none
is drawn. A copy whose holes are listed for a panel of that larger canvas
instead can count as a figure, and then the rule refuses the copies beside it.
That happens in four of the five pairs. The canvas of the third has an even
number of columns and so no panels, and one pair is all the solver needs.
Offline, the rules were run on 2,500 random divisions of the training grids into
objects, 500 of each grid, with each object described by its own cells. They
refuse 1,926 and draw nothing for 574, and none gives a wrong picture, against
1,906 without the validation rule. The rules were also run on 1,099 descriptions
of the fifteen training objects with one thing wrong: a number, the orientation,
or the holes, two numbers swapped, one property left out, a kind named, the
canvas given as the box, or an object left out, described twice, cut into its
pieces, or joined with another. They refuse 451, of which 200 pass the solver's
measuring, and 552 still give the right output, among them all 105 with a wrong
orientation, which no rule reads. Another 12 draw nothing. The other 84 give a
wrong picture, against 421 without the validation rule: 10 leave out a figure,
and 74 list as many holes as they should but in wrong places, such as a covered
cell in place of a hole, `[row, column]` places, or places counted from 1. The
rules hold only the length of the list against the measured volume, so they
cannot notice these. `agentic` notices all but 6 of the 96 on the training
pairs, by measuring the objects or with its training checks. In those 6 a
covered cell stands in place of a hole, and the shared space keeps its box and
its volume. The test input has no output to compare with, so there it would miss
any hole in a wrong place.

`dataset.f76d97a5.json` annotates the three original training pairs from
`data\training\f76d97a5.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.f76d97a5.json`, eight region instances in
total, two per pair. Every input and output retains its original canvas, colors,
positions, and zero cells: 3 by 3 in the first training pair and 5 by 5 in the
others. Each input shows a gray figure, color 5, on a ground of one other color,
4, 6, and 9 in the training pairs and 3 in the test pair, and the two fill the
canvas. Each output shows the same figure in the same place, in the color of its
ground, and the ground is gone. That is how the grid reads as a whole, and the
rules say just that. The objects are the figure and the ground, and no finer
object is needed. The whole grid as a single object would fall short: it would
have to shrink to the cells of its figure, and no number that the solver
measures gives their count. The grids of the second and third training pairs
both have 25 cells in a 5 by 5 box, but their figures have 10 and 7. Each object
is all the cells of one color, whether or not they touch, as in
`dataset.b1948b0a.json`, listed in reading order of each color's first cell: 4
and 5 cells of colors 4 and 5 in the first training pair; 10 and 15 of colors 5
and 6 in the second; 18 and 7 of colors 9 and 5 in the third; and 16 and 9 of
colors 3 and 5 in the test pair. The class takes no `kind`. It takes `x`, `y`,
`width`, `height`, `orientation`, and `volume`, then `color` as its only
descriptive property, with no cell list, output color, or canvas size, as in
`o716b6ab6bce9 is Object(x=1, y=0, width=4, height=5, orientation=0, volume=7, color=5)`
for the figure of the third training pair. The rules decide the kind from the
color, in the first of the two statements that the paragraphs on kinds above
show: `l3397` is the figure, as the repainted regions of `dataset.b1948b0a.json`
and `dataset.d511f180.json` are, and `l3652` is the ground, which fills all that
the figure leaves free, as the ground of `dataset.a740d043.json` does. Only the
color tells the two apart in every training pair. The figure is the larger
region in the first pair and the smaller one in the other two. It holds the
first cell of the canvas in the second pair only, and in the first two pairs
both regions have the whole canvas as their box. `agentic` also compares the
color with the region's cells, so a wrong one contradicts them. One case,
`if $Object.kind is l3397:`, holds the second of those statements and gives the
figure the color of its ground. The other, `if $Object.kind is not l3397:` with
the body `$Object.volume is 0`, leaves every other object no cell, so it is not
drawn. It asks for `is not l3397` instead of `is l3652` because an `unknown`
object, one in color 0 or with a word or a list for its color, is not drawn
either, nor is one whose implementation leaves the color out, which gives it the
kind `null`. The rules create one property, `kind`, and change only the figure's
`color` and the ground's `volume`. They give the same states in every order of
the rules and of the instances, with the rules declared before or after them.
Native snapshots start with the pair's `canvas_width` and `canvas_height`, and
output snapshots are captured with both of the pair's implementations together,
followed by `Object[:]`, because the figure reads its ground. Input masks retain
each pair's full-size input canvas and output masks the complete output, each
padded with `0` outside its region. The output mask of the ground is empty, and
merging the masks reproduces each pair's input and output. `output_canvas` is
`EXACT` because each output keeps its input's canvas, including the empty first
column of the third training output, which `FIT` would crop. Orientation is 0 in
both states, because every region is a pattern or a group of scattered cells and
none is turned. The objects, the deciding property, the rules, and the canvas
mode were fixed from the training pairs before the test pair was read, and the
same rules annotate it. The kinds are bare words and the class has no default,
so the message of the validation rule is the dataset's only quote.

The validation rule
`if $Object.kind is l3652 and not exactly 1 ground in Object: ground.kind is l3652:`
follows the rule that decides the kind and requires a ground to be the only one
on its canvas. With a second ground, such as a region of a third color, `the`
would give `null` and leave the figure without a color, and no check of
`agentic` would notice: offline, a test figure whose color was `null` passed all
of them. `Object.find` would take the color of the first ground instead, which
is right for a ground in parts but arbitrary for grounds of two colors. The rule
triggers `throw 'Ground {{$Object.id}} must be the only ground on its canvas'`,
which names the ground that came second. It asks nothing of a figure without a
ground, because the rules run as each object is added, and a figure that is
listed first has no ground yet. Offline, the rules were run on 1,780 divisions
of the training grids into objects of one color each, described by their own
numbers: all 780 of the first grid and 500 random ones of each of the other two.
They give the right output for the 404 that leave the ground whole, even with
the figure in parts, and refuse the 1,376 that cut the ground. Without the
validation rule, those 1,376 leave the figure without a color. The rules were
also run on 336 descriptions of the six training regions with one thing wrong: a
number, the orientation, or the color, two numbers swapped, one property left
out, a kind named, the canvas given as the box, the two colors exchanged, a
region left out, described twice, or cut into its connected pieces, or both
regions as one. They refuse 32, among them 24 of the 27 wrong colors of a
figure, which make it a second ground, and draw nothing for 15. Another 161
still give the right output, among them all 42 with a wrong orientation, which
no rule reads, and those with a wrong number for the ground, which is not drawn.
The other 128 do not: 62 give the figure a wrong size, 27 a wrong place or none,
24 the wrong color, and 15 no color. The rules cannot notice these. `agentic`
compares the numbers and the color with the region's cells and refuses every
wrong one, and its training checks find a region that is left out. A figure
without its row or column it refuses on the test input, and one without its
width, height, or volume is still drawn right. What it lets pass is a left-out
color, the ground's in every pair and the figure's on the test input.

`dataset.f9012d9b.json` annotates the three original training pairs from
`data\training\f9012d9b.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.f9012d9b.json`, four pattern instances in
total, one per pair. Every input and output retains its original canvas, colors,
positions, and zero cells: 5 by 5, 4 by 4, and 7 by 7 inputs with 2 by 2, 1 by
1, and 2 by 2 outputs in the training pairs, and 7 by 7 with 3 by 3 in the test
pair. Each object is one pattern, 21, 15, 45, and 40 cells, that starts over
after 2, 2, 3, and 3 columns and rows and fills its grid but for one rectangular
gap. Each output is the missing piece, whose cells look like the input cells
whole periods away. Of the five readings that fit the training pairs, the rules
take the one that also fills all 981 other rectangular gaps whose cells a
training pattern shows elsewhere.

The class takes no `kind`. After the six standard properties come `holes`, the
`[column, row]` places of the empty cells of the pattern's box in reading order,
counted from the corner of the grid like `x` and `y`, and `period`, the smallest
number of columns and of rows after which the pattern starts over, as in
`oc4c261af82c5 is Object(x=0, y=0, width=5, height=5, orientation=0, volume=21, holes=[[0, 3], [1, 3], [0, 4], [1, 4]], period=2)`
for the first training pair. The one case, for `l9100`, takes the columns and
rows of the gap as `width` and `height` and their product as `volume`. Then it
names for each hole the first cell whole periods away that is not a hole itself:

```nuc
$Object.source_cells is $Object.holes.flatMap(hole => (those row in $Object.y..<$Object.y + $Object.height@first, column in $Object.x..<$Object.x + $Object.width@first: (row - hole[1]) % $Object.period is 0 and (column - hole[0]) % $Object.period is 0 and [column, row] not in $Object.holes)[:1])
```

So the state names an input cell for every output cell, and whoever draws the
piece copies its color. The rules create `kind` and `source_cells` and leave
`x`, `y`, and `orientation` at 0. Masks and native snapshots are made as in
`dataset.62c24649.json`, and `output_canvas` is `FIT`, because the piece is
smaller than its grid.

The validation rule
`if $Object.kind is not l9100 or Object.length > 1 or $Object.volume is not $Object.source_cells.length:`
asks for one object, because two pieces would be drawn over each other, and for
one rectangular gap that the pattern shows again, because the case makes the
piece a full box. Its message is the dataset's only quote. The rules give the
same states in any order. Offline, they refused all 541 divisions into two or
more objects that were tried and 379 of 500 random wrong descriptions. Of the
others, 56 still give the right output, 15 draw nothing or leave a color open,
and 50, with holes in wrong places or a wrong period, draw a wrong picture,
which only a comparison with the output shows.

`dataset.fafffa47.json` annotates the five exact original training pairs from
`data\training\fafffa47.json`, in order, followed by its test pair at the same
level, in the single canonical `dataset\dataset.fafffa47.json`, twelve
whole panel-figure instances in total, two per pair.
Every input retains its original 6 by 3 canvas, 6 rows of 3
columns, and every output its original 3 by 3 canvas, with their colors,
positions, and zero cells. Each input shows
two equal 3 by 3 panels stacked vertically, a color-9 figure in the top half of
the canvas and a color-1 figure in the bottom half; each object is the whole
figure of one panel, including disconnected pieces, as in the bottom figures of
the second and third training pairs, and zero cells are background. Each
output is one panel: it lays the two panels over each other at
matching panel
coordinates and paints color 2 every cell that both leave empty, the complement
of the figures' union, while every other cell is 0. The panels' colors do not
matter, only which cells each panel leaves empty. The big-picture formulation
of `dataset.dae9d2b5.json`, which registers its two panel figures and lets the
solver compose their union from each figure's own mask, falls short here:
merging masks only adds nonzero cells, so no composition of the figures' masks
gives the cells that neither covers. Each figure therefore carries the empty
space of its panel, read as a stencil whose holes are its empty cells, and the
output is the overlap of the two stencils' holes, the cells through which both
panels are open. The class takes the optional `kind` first, then `x`, `y`,
`width`, `height`, `orientation`, and `volume`, where `width` and
`height` are the column and row counts of the figure's box, the nonzero
bounding box of its input mask, and `volume` the number of its nonzero cells,
then `holes`, the `[column, row]` cells of its panel that
the figure leaves empty, counted from the panel's top-left corner in reading
order, as a list, such as `[[0, 0], [0, 1]]` for the top figure of the first
training input. It takes no color, cell list, panel index, or canvas size.
The figure boxes are 3 by 3, rows by columns, except the
bottom figures of the third and fifth training pairs, 2 by 3 at `y` 4, and the
top figure of the fifth, 3 by 2 at `x` 1; each implementation passes `width`
and `height` right after `y`. Every implementation passes its figure's kind
as a bare word, `kind=l9100`, so no instance takes the
default. The figures' own cells would serve as well only
if a rule could list a panel's cells, and accepted Nucleoid has no integer
range: `range`, `Array`, and `Object` are undefined, lists have no `keys` or
`entries`, and `map` passes its callback no index. The empty cells are
therefore the input property. One class-level conditional,
`if $Object.kind is l9100:`, selects the panel figures by their kind
with the comparison `is` of [NUC 86](../docs/nuc-0086.md), so an object of any
other kind is left alone, and its body holds the seven rules in this order; the
condition reads the live kind, which never changes, because no rule assigns
`kind`, so each figure keeps its input kind in its output. The seven rules
share one body because separate `if` rules
with the same condition replace each other: seven of them would leave only the
last, `$Object.volume is $Object.points.length`, with no `points` to count. One rule
introduces `points`, which is absent before the rules run, as
`$Object.holes.filter(hole => all figure in Object.filter(other => other.kind is l9100): figure.holes.includes(hole))`:
the holes of the figure's own panel that every panel figure's panel also has,
read with the quantifier `all` of [NUC 62](../docs/nuc-0062.md) over the
class's population filtered to the panel figures, and with `includes`, which
matches `[column, row]` lists by the deep equality of
[NUC 61](../docs/nuc-0061.md). The filter reads the live kind as well. One
rule introduces `fill_color` as 2, and four rewrite the box to the bounding box of
`points` with the list
extremes of [NUC 69](../docs/nuc-0069.md): `$Object.points.min(point => point[0])`
gives `x` and `$Object.points.min(point => point[1])` gives `y`, while
`$Object.points.max(point => point[0]) - $Object.x + 1` and
`$Object.points.max(point => point[1]) - $Object.y + 1` give `width` and `height`,
the box's column and row counts, and the last rule,
`$Object.volume is $Object.points.length`, counts the shared empty cells. Both
figures of a pair thus reach the same output state apart from their `id` and
`holes`: each becomes the shared empty space, and their identical masks
compose to the output. The
`points` rule reads the holes of every panel figure, so it needs the whole
world, while objects of any other kind take no part in it: without the filter,
an object of another kind beside the two figures, such as a ring of eight
cells whose panel is empty only at its center, would share no hole with them
and leave their `points` empty and their boxes `null`. The rules give the same
states in either instance order and with the conditional declared after the
instances. The body runs its rules in order, and the rules for `x`, `y`,
`width`, `height`, and `volume` read the `points`, `x`, and `y` that the rules
before them set, so the rules keep their order; in reverse order they would
read those properties before the body sets them, and most states would differ.
They leave `orientation` and `holes` unchanged and create no other property, so
each output state adds `points` and `fill_color` to its input state's
keys. Native snapshots start with the pair's `canvas_width` and
`canvas_height`. For each input state, run the class and one implementation.
For output states, run the class, all declarations and both implementations,
then `Object[:]`. Kinds identify the geometry: `l9100` is a single shape, as in
`dataset.28bf18c6.json` and `dataset.dae9d2b5.json`, which each figure keeps
when it becomes the empty space that every panel shares, the cells listed in
`points`. A kind that
no rule names, such as the default `default` of an implementation that leaves
out `kind`, or an invented one, is left alone; the default
applies to no pair. Input masks
retain each pair's full-size 6 by 3 input canvas and output masks the complete
3 by 3 output, padded with `0` outside the figure or the shared empty space;
the two figures of a pair share one output mask, and merging the
masks reproduces each pair's input and output. The six
pairs keep the older instance fields `input_x` through
`output_orientation`, which most datasets leave out.
Their `output_x`/`output_y` fields
record the shared space's nonzero bounding-box origin, 0 and 0 except 1 and 0
in the second training pair and 0 and 1 in the test pair, equal to
`output_value.x`/`output_value.y`, and the output states' `width` and `height`
are its box, 2 by 1, 3 by 1, 3 by 3, 3 by 2, and 1 by 3, rows by columns, in
the training pairs. `output_canvas` is `FIT`, because each output is one panel,
smaller than the two-panel input canvas that `EXACT` keeps, and `FIT` frames
the third training output exactly. It crops the composed canvas to the shared
space, though, which spans the panel only in that pair; the other four
training outputs keep empty border rows or columns, which neither mode
retains. The solver places every output crop at its output position, so the
top half of its composed canvas equals every training output, but no current
mode frames the canvas to one panel. Orientation is 0 in both states for every
object. Every figure is a pattern, neither a line, a corner, nor a chevron,
and every training output's shared space reads 0 as well: a vertical two-cell
line without a head in the first pair, and scattered cells or a pattern in the
others. No rule sets `orientation`. The test output's two cells touch only at
a corner, a line that falls to the right, which the shape convention reads as
135; the rules, fixed from training outputs that all read 0, do not turn it,
so its output state keeps 0. The declarations write their assignments with `is`
and their kinds as bare words, with no quoted string, and the
implementations pass bare kinds, so the class default `'default'` is the
dataset's only quote. The test pair follows the training pairs at the same
level and is annotated by the same rules.

`dataset.ff28f65a.json` annotates the eight original training pairs from
`data\training\ff28f65a.json`, in order, followed by its three test pairs, in
the single canonical `dataset\dataset.ff28f65a.json`, thirty-four square
instances in total, one to five per pair. Every input retains its original
canvas of 3, 5, 6, or 7 rows and as many columns, and every output its original
3 by 3 canvas, with their colors, positions, and zero cells. Each input shows
red squares of two by two cells, color 2, scattered over the grid. Its output
has one blue cell, color 1, for each of them. From one square to five, the cells
fill the five of a die in reading order: the two upper corners, the middle, and
the two lower corners.

So an output only says how many squares there are. Of 20 numbers of an input
that were compared, only the number of squares and that of their cells have
exactly one value for each of the five different training outputs. Of the 15,120
orders in which five of the nine cells can fill up, only this one gives all
eight training outputs. The pairs leave open which square becomes which cell,
because the picture is the same either way, so the rules take the squares in
reading order too. They also leave open a sixth square, whose cell the rules
would set below the third row.

Each object is one whole square, the figure seen first, and becomes one cell.
All squares of a grid as one object give the same outputs with as many
statements, but only by dividing its cells by four and listing the ones to draw.
The class, the masks, and the native snapshots are as in
`dataset.bc1d5164.json`. The one case first says which of the nine output cells
is the square's own, counted in reading order from 0:

```nuc
$Object.cell_index is 2 * count other in Object: canvas_width * other.y@first + other.x@first < canvas_width * $Object.y@first + $Object.x@first
```

The count is the number of squares before this one, as in
`dataset.746b3537.json`, and doubling it skips every second cell. Here two
squares can share a row or a column, so one number holds both. The count reads
their places with `@first`, because the case moves them: with live ones, 38 of
300 random grids came out wrong. The column is then `$Object.cell_index % 3` and
the row `Math.floor($Object.cell_index / 3)`. The rules create `kind`,
`cell_index`, and `fill_color`. `orientation` is 0 in both states, because
neither a square nor a cell points anywhere. `output_canvas` is `FIT`, because
an output is 3 by 3 whatever the size of its input. `FIT` crops the rows and
columns that fewer than four cells leave empty, and so does the solver's score.

The validation rule, `if $Object.kind is not l9100:`, asks for one whole square,
because the output shows the number of objects. In four training pairs and all
three test pairs, two squares touch at a corner, and `agentic` joins such
squares unless it is told otherwise. As one object they would count only once.
The message is the dataset's only quote. The rules give the same states in any
order, and the solver's practice copies end in them too, because a square looks
the same after a quarter turn. The rules were fixed from the training pairs
before the test pairs were read, and they annotate them unchanged. Offline, they
refused all 567 other divisions that were tried and 295 of 500 wrong
descriptions. Of the others, 185 still give the right output, because a place
only puts the squares in order. `agentic` notices 16 of the last 20 by
measuring, but not the 4 that describe a square twice.

## ARC dataset command

Run `/arc-dataset [<puzzle-id>] [--continuous <true|false>] [--strategy-policy <absolute-json-path>]`
to take one training puzzle after another through the workflow in its
[skill](../.claude/skills/arc-dataset/SKILL.md), from the dataset to the commit.
One puzzle is one round:

1. The [arc-dataset](../.claude/agents/arc-dataset.agent.md) agent writes the
   puzzle's instruction dataset, using any dataset in `dataset` as a
   reference, and regenerates [`dataset.pdf`](dataset.pdf). It designs with
   gestalt perception: it starts from the big
   picture, each grid's figures and their relations, writes declarative
   statements at that level, and goes down to single cells only when the big
   picture cannot express what the training pairs show. It prefers
   declarative, higher-order rules over every object. If
   accepted Nucleoid cannot express the rules the training pairs need that way,
   it writes nothing and requests one Nucleoid enhancement instead,
   whose idea may come from the [language reference](../docs/README.md) or
   the documentation it links to.
2. A requested enhancement goes through the usual NUC proposal and independent
   evaluation stages as a single-proposal request, using the existing UCB1
   proposal-strategy learner. The dataset is then written with the frozen
   candidate's runtime.
3. The default solver, `agentic`, runs the puzzle once, with that candidate's
   runtime when there is one and with a harness home and log directory of its
   own, while the workflow waits up to 30 minutes for it. Exit status `0` is an
   exact match; a run still going at 30 minutes is killed and does not pass.
   The workflow never runs `static`, or `agentic` with another harness than
   OpenCode.
4. The requested NUC follows the automatic acceptance rule. A compile error, a
   failing test or a backward-compatibility break rejects it. Otherwise an
   exact match or an evaluator acceptance makes it Accepted, and any other
   result makes it Automatic-Accepted, with the policy results recorded in the
   NUC.
5. Whenever a quote is used in `dataset`, the workflow triggers
   `/nuc-proposal` for a version without it. A dataset drops every quote that
   accepted Nucleoid can already read as a bare word.
   - For the quotes no accepted, Draft or Rejected NUC covers, the workflow
     prepares one quote-free NUC after the run, through the same stages.
   - Its bare words are always on. The user has accepted in advance its one
     compatibility break: an undefined bare word that raised `ReferenceError`
     reads as its own text.
   - It is never run against the puzzle. It is decided on its evaluation
     under the automatic acceptance rule, and it has its own
     `NUC <number> <Title>` commit.
6. The workflow sets `puzzle_id` in `agentic/arc.config.json` before the run
   without changing any solver's TypeScript.
   When the dataset, the candidate, or the run shows that the solver needs a
   change, the final report suggests it for review.
7. The workflow then creates or updates the puzzle's progress record,
   `docs\ARC-NUC-<puzzle_id>.md`, in the format of the existing records such as
   [ARC-NUC-0ca9ddb6](docs/ARC-NUC-0ca9ddb6.md): a gestalt overview of the
   puzzle zoomed out to its figures, their relations, and its whole change,
   the dataset, any NUC and its outcome, every run's exit status and
   difference, and the open items. Every round brings the gestalt
   overview up to date, and the record keeps earlier runs.
8. At the end of the round, the workflow commits its own changes in one commit
   and pushes it: the dataset, its README paragraph, the regenerated
   `dataset.pdf`, its reporting-list entry, the default `puzzle_id`, the
   [dataset grammar](arc.ebnf), and the progress record, as far as it changed
   and kept them, never another session's changes. A requested NUC's outcome has
   its own `NUC <number> <Title>` commit, pushed when the outcome is decided.

Then the workflow starts over with another puzzle, without asking, until no
puzzle is left to take. `--continuous` is `true` by default; `--continuous false`
stops the workflow after one round.

- A puzzle ID and a hint belong to the first round. Every later round chooses
  its own puzzle, and no round takes a puzzle that an earlier one took.
- A run that does not pass and a rejected NUC do not stop the loop. Neither does
  a puzzle that ends without a dataset, for example because it needs an
  enhancement and there is no strategy policy. The workflow reports it and takes
  the next one.
- The loop pauses only on a blocker that the next round would meet as well, such
  as a runtime that does not build, a model that a run cannot reach, or a push
  that cannot be completed.

To get only the dataset, say so in the request. The workflow then stops after
the first step, leaves the files uncommitted and starts no other round. An audit
or a repair of existing datasets works the same way.

Until 24-Dec-2026 the whole workflow had a command of its own,
`/arc-purposal`, and `/arc-dataset` wrote only the dataset. Older progress
records in `docs` still name both that way.

Without a puzzle ID, and in every round after the first, the workflow chooses a
puzzle from `data\training`. It skips the [genesis puzzle](#genesis-puzzle),
every puzzle that already has a `dataset.<puzzle_id>.json`, and every puzzle
that an earlier round took. It then takes the puzzle whose largest training
matrix has the fewest cells, breaking ties by the fewest total training cells
and then by the lowest ID. Only training pairs are measured.

Every requested NUC requires a retained strategy-policy checkpoint, or an
explicit `--strategy-policy <absolute-json-path>` outside the repository.
For an initial trial, supply the empty-history policy from the
[existing NUC bandit contract](../CONTRIBUTING.md#reward-driven-proposal-strategies).
There is no automatic initialization/reset; missing or invalid state ends the
round before drafting or a solver run. A dataset-only invocation needs no
policy, and neither does a puzzle that needs no enhancement. The policy given
with the command starts the first NUC only, and later rounds continue from the
latest checkpoint.
Selection happens before drafting, and the independent evaluator updates
from verified NUC usefulness/cost evidence before the ARC run. The session
learning result retains the latest checkpoint for the next authorized NUC;
unscored trials keep the prior head. ARC answers, scores and acceptance never
train this learner, which does not train LLM weights or authorize extra runs.

Append `--hint <text>` to suggest the objects of the first round's puzzle, their
roles, or its transformation, placing `--continuous` and `--strategy-policy`
before it when supplied. Only the arc-dataset agent receives the hint, and it
keeps only what the training pairs confirm.

The scored run makes paid OpenRouter calls, which need no approval, and shows
the expected test grid, so it runs once, is never repeated to obtain a pass,
and its output never feeds back into the dataset or the candidate. Further
runs, as many as help to verify the proposal, are recorded beside it and never
change its outcome. The
[ARC instructions](../.claude/rules/arc.instructions.md) require an
object-oriented Nucleoid world model, training-only rule inference, and
exact-grid evaluation without test-answer leakage.

ARC LLM exchanges follow **JSON data in, JSON data out** for every message,
including injected examples and retry feedback. Natural-language
prompts and prose hidden in JSON values are forbidden; executable Nucleoid code
travels in explicit JSON string fields. Learning and prediction requests,
injected instruction examples, and control IDs each serialize one complete
JSON document. Responses are validated before symbolic execution or composition.

## JSONL Review Tools

Run `bun run tools` in `static/` and open **http://127.0.0.1:3000**. This builds the browser
TypeScript and starts a local server; no API keys or additional dependencies are
needed. Puzzles are solved separately, with `bun start` in `arc/`.
Set `PORT` to use a different port.

Choose or drop a `.jsonl` or `.ndjson` file containing one valid JSON value per
line. Blank lines are ignored; invalid JSON reports its source line and leaves
the current dataset intact. Every imported record starts in **Unsupervised**.
Search or page through the list and select a record to see its formatted,
readable JSON. Ordinary arrays containing only primitive values stay on one
line, so ARC matrices display one row per line. String values in `code`,
`declarations`, `implementation`, and `output_code` appear as indented, multiline
code, including nested properties and arrays of snippets. Code arrays expand
one entry per block in the readable view. Nucleoid's `'use declarative'` and
`'use imperative'` directives also identify code strings in other properties.
This is display-only: code is never executed, and the saved strings are
unchanged. If a code snippet cannot be formatted, the view shows the original
string with a formatting error.
Click **Edit JSON** to edit valid JSON, or **Readable view** to preview edits
before saving.

Review or edit a record, then click **Mark supervised** (or press
**Ctrl/Cmd + Enter**). Its saved JSON moves to the **Supervised** list, and the
next unsupervised record is selected. Labeling is review status only: no label
or other metadata is added to your JSON. Supervised records can be edited and
saved or moved back to Unsupervised.

Use **Download supervised** and **Download unsupervised** to export the lists
separately as `<filename>.supervised.jsonl` and
`<filename>.unsupervised.jsonl`. Exports retain source order, preserve duplicate
records, and contain compact JSON with one record per line. An empty list
downloads as an empty file. Save or reset pending edits before downloading.
Formatting preserves number precision, duplicate object keys, and string
escapes.

Files are processed entirely in the browser, not uploaded or stored on the
server. Review progress lasts for the current page session, so download both
lists before closing or reloading. The app warns before discarding unsaved
edits or unexported review changes. Reimporting an export treats its records as
unsupervised again.

## ARC Benchmark

The ARC benchmark provides a dataset and evaluation benchmark designed to test the reasoning abilities of AI models. The Abstraction and Reasoning Corpus (ARC) benchmark, introduced by François Chollet, tests an AI's ability to demonstrate general intelligence rather than task-specific performance. Unlike traditional benchmarks that focus on training models on large, fixed datasets, ARC assesses how well an AI system can generalize, reason abstractly, and solve novel problems using limited information—skills akin to human cognitive abilities. It challenges AI to learn and adapt without task-specific training, emphasizing flexibility and the capacity to understand and apply abstract relationships. Designed with problems that a human can solve using common sense and basic reasoning, ARC remains difficult for AI, highlighting the gap between current models and true human-like cognitive capabilities. This benchmark is seen as a significant step toward developing Artificial General Intelligence (AGI), as it requires AI systems to exhibit foundational skills like inductive reasoning, analogy-making, and adaptability, pushing AI research toward more human-like problem-solving abilities.

https://arcprize.org

![ARC Puzzle Example](https://github.com/user-attachments/assets/41701a8e-5639-4f35-96ae-f4815dbd59cc)

## Nucleoid Approach

Nucleoid aka `nuc` approaches Neuro-Symbolic AI with introducing an intermediate language. Briefly, Nucleoid is a declarative, logic-based, contextual runtime that tracks each statement in declarative syntax and dynamically creates relationships between both logic and data statements in the knowledge graph to used in decision-making and problem-solving process.

> **Essential intelligence** is integration of pattern, data and logic.

This concept is also introduced in *Thinking, Fast and Slow* by Daniel Kahneman, where System 1 operates through pattern recognition, while System 2 applies logical reasoning. Data acts as the bridge, enabling collaboration between these systems to yield insights based on both probabilistic and deterministic information. However, the real challenge lies in enabling effective collaboration between the two systems so they can understand and support one another.

We've found that using an intermediate, ubiquitous language is highly effective beyond NLP and CoT methods, as it allows both pattern recognition and logical reasoning to be represented through 5GL, facilitating seamless bidirectional communication between the systems.

### Process Flow

The reference solver goes through fixed stages. The agentic solver first
searches the datasets for the ones most like the puzzle. Then an agent
chooses its workbench calls, and the workbench keeps the order of the
steps and counts how often each fails. Both use `data/training`,
`dataset/`, `arc.ebnf` and the same Nucleoid executable. The expected test
grid is for scoring, not an input to a solver step.

Each version has a diagram of its own, from its command, a script in
`arc/package.json`, to its exit status. Every step begins with who does it,
and its color and shape repeat that:

- `MODEL`, purple with round corners: a request to the language model, or in
  the search of `agentic` to a decision model.
- `NUCLEOID`, orange with double sides: a run of the Nucleoid executable.
- `CODE`, gray with square corners: TypeScript. Hexagons are its decisions.
- `MCP CLIENT` and `MCP SERVER`, teal with a thick border, only in `agentic`:
  the two ends of the Model Context Protocol. Thick arrows are its traffic.

A dashed arrow is the way that an error takes. When a run fails, `arc.ts`
shows the error, the log keeps the work so far with the exception, and the
exit status is `1`. An error before the log opens, such as an invalid ID,
leaves no log.

#### Flow of the static solver

```mermaid
---
title: "static · Fixed pipeline: the program decides every step"
config:
  flowchart:
    wrappingWidth: 200
    padding: 6
    nodeSpacing: 14
    rankSpacing: 4
    titleTopMargin: 14
    subGraphTitleMargin:
      top: 2
      bottom: 8
---
flowchart LR
    subgraph START["Start · static/arc.ts, static/src/flow.ts"]
        direction TB
        cmd(["In arc/: bun run static &lt;id&gt;"])
        main["CODE · <b>main</b><br/>Reads the environment file and the ID. Without one: puzzle_id of arc.config.json"]
        log["CODE · <b>start</b><br/>PipelineLog saves logs/&lt;id&gt;.log.json at every step and archives the last log in logs/history"]
        load["CODE · <b>arc_dataset.load</b><br/>data/training/&lt;id&gt;.json: all training pairs, the first test pair"]
        ver[["NUCLEOID<br/><b>nucleoid.version</b>"]]
        cmd --> main --> log --> load --> ver
    end

    subgraph LEARN["Learn · static/src/learning.ts"]
        direction TB
        define("MODEL · <b>learning.define</b><br/>Once: class, rules and output canvas of all pairs")
        subgraph PAIR["For each training pair"]
            direction TB
            insts("MODEL<br/><b>learning.instances</b><br/>Its objects, given all rejected attempts")
            enc("MODEL · <b>learning.encode</b><br/>Per object two requests: object.orientation, object.implementation")
            ins[["NUCLEOID<br/><b>learning.instantiate</b><br/>Per object: its input state"]]
            exe[["NUCLEOID<br/><b>object.execute</b><br/>The rules: output states"]]
            settle["CODE · <b>object.settle</b><br/>To each object its state"]
            insts --> enc --> ins --> exe --> settle
        end
        third{{"Third error of all<br/>pairs together?"}}
        lfail(["RUN FAILS"])
        define --> PAIR
        PAIR -.->|any error| third
        third -->|"no: same<br/>pair again"| PAIR
        third -->|yes| lfail
    end

    subgraph SYNTH["Synthesize · never ends the run"]
        direction TB
        subgraph COPY["An error drops the pair's copies"]
            direction TB
            syn["CODE<br/><b>synthesis.synthesize</b><br/>Per training pair: a copy of each object, moved one cell right and down and turned by 90 degrees"]
            senc("MODEL<br/>Per copy two requests: object.orientation, object.implementation")
            sexe[["NUCLEOID<br/><b>nucleoid.run</b><br/>Per copy its input state, then the rules once"]]
            syn --> senc --> sexe
        end
        subgraph DRAWN["An error drops the copy"]
            direction TB
            sren("MODEL · <b>prediction.render</b><br/>Per copy: its drawing")
            sval["CODE<br/><b>synthesis.validate</b><br/>Drops a copy drawn with other x, y, width, height or volume than its state"]
            sren --> sval
        end
        scom["CODE<br/><b>synthesis.compose</b><br/>The copies left make one more example pair"]
        COPY --> DRAWN --> scom
    end

    subgraph PREDICT["Predict · static/src/prediction.ts"]
        direction TB
        subgraph ONCE["For the test input"]
            direction TB
            comps["CODE<br/><b>prediction.components</b><br/>Groups of touching cells"]
            pinsts("MODEL<br/><b>prediction.instances</b><br/>Per component: its objects,<br/>given rejected attempts")
            penc("MODEL<br/><b>prediction.encode</b><br/>Per object two requests,<br/>as in learning.encode")
            pins[["NUCLEOID<br/><b>prediction.instantiate</b><br/>Per object: its input state"]]
            comps --> pinsts --> penc --> pins
        end
        pexe[["NUCLEOID<br/><b>object.execute</b><br/>The rules:<br/>output states"]]
        psettle["CODE<br/><b>object.settle</b>"]
        pthird{{"Third error?"}}
        pfail(["RUN FAILS"])
        ONCE --> pexe --> psettle
        psettle -.->|"error in either"| pthird
        pthird -->|"no:<br/>again"| ONCE
        pthird -->|yes| pfail
        ONCE -.->|error| pfail
    end

    subgraph SCORE["Draw and compare"]
        direction TB
        ren("MODEL · <b>prediction.render</b><br/>Per object: its drawing, placed by code at its state's x, y")
        mer["CODE · <b>Matrix.merge</b><br/>One grid of all drawings. <b>Matrix.frame</b>: EXACT keeps its size, FIT crops it"]
        dif["CODE · <b>Matrix.difference</b><br/>First use of the expected grid: the wrong cells. log.complete saves them"]
        ok(["Exit status: wrong cells, at<br/>most 255. 0: exact match"])
        ren --> mer --> dif --> ok
    end

    subgraph LEGEND["Who does a step"]
        direction TB
        kmodel("MODEL · One request by<br/>llm.ts and openrouter.ts,<br/>with datasets, the<br/>grammar arc.ebnf or both,<br/>except prediction.render.<br/>Never repeated. A cached,<br/>empty or non-JSON answer<br/>is an error")
        knuc[["NUCLEOID · One run of the executable by nucleoid.ts"]]
        kcode["CODE · Plain TypeScript"]
        kfail(["RUN FAILS<br/>An error without an arrow leads here too. log.fail keeps the partial log.<br/>Exit status 1"])
        kmodel ~~~ knuc ~~~ kcode ~~~ kfail
    end

    START ------> LEARN
    LEARN ------> SYNTH
    SYNTH ------> PREDICT
    PREDICT ------> SCORE
    PREDICT ~~~~~~~ LEGEND

    classDef start fill:#e4f1ff,stroke:#3468a3,color:#162a42
    classDef model fill:#d9c8f5,stroke:#6a3fb0,color:#2a1650
    classDef nucleoid fill:#ffe7b8,stroke:#b57700,color:#4a3000
    classDef code fill:#f5f8fc,stroke:#70869e,color:#162a42
    classDef done fill:#def7ec,stroke:#158361,color:#10503e
    classDef failed fill:#fff0eb,stroke:#bc4933,color:#7e291b
    classDef group fill:none,stroke:#70869e
    class cmd start
    class define,insts,enc,senc,sren,pinsts,penc,ren,kmodel model
    class ver,ins,exe,sexe,pins,pexe,knuc nucleoid
    class main,log,load,settle,syn,sval,scom,comps,psettle,mer,dif,kcode,third,pthird code
    class ok done
    class lfail,pfail,kfail failed
    class START,LEGEND,LEARN,PAIR,SYNTH,COPY,DRAWN,PREDICT,ONCE,SCORE group
```

`static/src/flow.ts` calls every step. A name such as `learning.define` stands
for a function of `learning.ts`, in `static/src/` or `static/src/lib/`. A step
has the same name in both solvers, so `learning.define` does the work of the
agentic tool `define`. The flow uses `milestone.ts` in `static/src/lib/` for
the terminal display, and `pipeline-log.ts` there with the static solver's own
`run-log.ts` for [run checkpoints](#run-logs-and-retries). It shares two
training retries across pairs and allows two retries of a failed rules
execution on the test input, each of which starts again with the input's
components and instances. Any other error in the prediction ends the run at
once.

`llm.ts` adds the instruction datasets and the grammar `arc.ebnf` to a
request. `prediction.instances`, `prediction.render` and, for a test object,
`object.implementation` get no datasets; the table in
[Instruction datasets](#instruction-datasets) says what the other calls get
of them. `object.orientation` and `prediction.render` get no grammar.

An error in the synthesis never ends the run. When a copy's drawing fails or
disagrees with the copy's output state, only that copy is dropped. Any other
error drops every copy of the pair.

#### Flow of the agentic solver

```mermaid
---
title: "agentic · Agent at a workbench: the model picks every tool call"
config:
  flowchart:
    wrappingWidth: 214
    padding: 6
    nodeSpacing: 14
    rankSpacing: 10
    titleTopMargin: 14
    subGraphTitleMargin:
      top: 2
      bottom: 8
---
flowchart LR
    subgraph START["Start · agentic/arc.ts, agentic/src/flow.ts"]
        direction TB
        cmd(["In arc/: bun start &lt;id&gt;<br/>or bun run agentic &lt;id&gt;"])
        conf["CODE · <b>loadConfig</b><br/>agentic/arc.config.json or<br/>--config, checked by agentic/src/config/schema.ts. Without an ID: its puzzle_id"]
        jour["CODE · <b>createJournal</b><br/>Journal saves agentic/logs/&lt;id&gt;.log.json at every event and archives the last log in agentic/logs/history"]
        env["CODE · <b>loadEnvironment</b><br/>Reads the environment file that the settings name"]
        build["CODE · <b>createFlow</b><br/>agentic/src/app.ts builds the parts that the settings name"]
        load["CODE · <b>puzzles.load</b><br/>data/training/&lt;id&gt;.json:<br/>all training pairs,<br/>the first test pair"]
        ver[["NUCLEOID<br/><b>runtime.version</b>"]]
        find("MODEL · <b>Flow.findRelated</b><br/>Asks a decision model, in two requests, which datasets are most like the training pairs, and lists the 5 closest. If that fails, the run goes on without them")
        bench["CODE · <b>new Workbench</b><br/>Gets the training pairs, the test input and the datasets found. Its MCP server starts on a free port with a new token"]
        cmd --> conf --> jour --> env --> build --> load --> ver --> find --> bench
    end

    subgraph BENCH["Workbench · agentic/src/workbench/"]
        direction TB
        subgraph CALL["One MCP request"]
            direction LR
            srv["MCP SERVER<br/><b>WorkbenchServer</b><br/>127.0.0.1, path /mcp, only<br/>with the token. tools/list:<br/>the tools and their schemas"]
            disp["CODE · <b>Workbench.call</b><br/>One call at a time. Checks the tool's name, its JSON arguments and whether its step is open now. Counts repeats"]
            srv --> disp
        end
        subgraph TOOLS["The tool runs"]
            direction TB
            tcode["CODE<br/><b>puzzle</b><br/><b>examples</b><br/><b>grammar</b><br/><b>status</b><br/><b>components</b><br/>of a grid"]
            tnuc[["NUCLEOID<br/><b>define</b>: class, rules<br/><b>instances</b>:<br/>input states<br/><b>execute</b>:<br/>output states<br/><b>synthesize</b>: copies"]]
            tsub["CODE<br/><b>render</b>: one drawing<br/><b>submit</b>: every step<br/>done, no open check<br/>or override. Merges,<br/>frames and freezes<br/>the prediction"]
        end
        subgraph LOOP["The loop · loop.ts, attempts.ts · left out with --no-loop"]
            direction TB
            learn["CODE · <b>1 · Training pairs</b><br/>instances, execute. After an error of Nucleoid or a wrong state: up to 3 different sets of instances"]
            redo["CODE · <b>define</b><br/>A different declaration, in training at most 3: the tries start again"]
            back["CODE · <b>The closest one</b><br/>The declaration with the fewest wrong states is in force again"]
            copy["CODE · <b>2 · Synthesized pair</b><br/>synthesize, render. At least 1 must pass. A failed one is skipped for good, another is next"]
            predict["CODE · <b>3 · Test input</b><br/>instances, execute, render. After an error of Nucleoid: up to 3 different sets of instances"]
            last["CODE · <b>4 · submit</b>"]
            learn --> copy --> predict --> last
            learn -.->|"all sets<br/>failed"| redo
            predict -.->|"all sets<br/>failed"| redo
            redo --> learn
            redo -.->|"3 failed in<br/>training"| back
            back --> copy
        end
        subgraph ANSWER["One JSON answer"]
            direction TB
            yes["CODE · <b>ok: true</b><br/>Result, open checks, remaining steps"]
            no["CODE · <b>ok: false</b><br/>Refused: error, issues. At most it uses up a try, skips a synthesized pair or ends the loop"]
        end
        CALL --> TOOLS --> LOOP --> ANSWER
    end

    subgraph SOLVE["Solve · agentic/src/flow.ts, agentic/src/conductor/"]
        direction TB
        attach["MCP CLIENT · <b>Another agent</b><br/>With conductor <b>attach</b>: the run prints URL and token and waits up to 3600 s for submit"]
        host["CODE<br/><b>HarnessConductor.conduct</b><br/>OpenCode, the default, Pi or Qwen Code in a worker thread, one session. Waits up to 30 s for the tools"]
        subgraph TURN["One turn, at most 60 requests"]
            direction TB
            msg["CODE · <b>Conversation.solve</b><br/>First, or from scratch: operation solve, puzzle_id. Later: operation continue, reason, status"]
            ask("MODEL · <b>One request</b><br/>The agent solver calls tools, or stops")
            tool["MCP CLIENT · <b>The harness</b><br/>arc_&lt;tool&gt; calls, one by one"]
            msg --> ask
            ask -->|calls| tool
            tool -->|answers| ask
        end
        frozen{{"Prediction submitted?"}}
        turns{{"Third turn?"}}
        stop["CODE · <b>HarnessHost.close</b><br/>Interrupts the session, which cuts off a request under way, and closes the harness"]
        cfail(["RUN FAILS"])
        dif["CODE · <b>crop</b>, <b>difference</b><br/>First use of the expected grid: it and the result are cropped, then the wrong cells. journal.complete saves them"]
        ok(["Exit status: wrong cells, at<br/>most 255. 0: exact match"])
        host --> TURN
        attach ----->|submit| dif
        TURN -->|"no call, submit<br/>or 5 repeats"| frozen
        frozen -->|no| turns
        frozen -->|yes| stop
        stop --> dif
        dif --> ok
        turns -->|"no: next turn,<br/>after repeats<br/>from scratch"| TURN
        turns -->|yes| cfail
        TURN -.->|"3600 s are over,<br/>harness failed,<br/>internal_error"| cfail
    end

    subgraph LEGEND["Who does a step"]
        direction TB
        kmodel("MODEL · One request,<br/>repeated when it fails.<br/>The search makes two")
        knuc[["NUCLEOID · One run<br/>of the executable,<br/>at most 60 s"]]
        kcode["CODE · Plain<br/>TypeScript"]
        kmcp["MCP · Model Context<br/>Protocol over HTTP,<br/>also the thick arrows"]
        kfail(["RUN FAILS<br/>An error without an arrow leads here too. The partial log stays. Exit status 1"])
        kmodel ~~~ kmcp
        knuc ~~~ kfail
        kcode ~~~ kfail
    end

    START ---> SOLVE
    SOLVE ====>|tools/list| BENCH
    SOLVE ====>|tools/call| BENCH
    BENCH ====>|answers| SOLVE
    SOLVE ~~~~~ LEGEND

    classDef start fill:#e4f1ff,stroke:#3468a3,color:#162a42
    classDef model fill:#d9c8f5,stroke:#6a3fb0,color:#2a1650
    classDef nucleoid fill:#ffe7b8,stroke:#b57700,color:#4a3000
    classDef code fill:#f5f8fc,stroke:#70869e,color:#162a42
    classDef mcp fill:#cdeef2,stroke:#0b7285,color:#083d47,stroke-width:3px
    classDef done fill:#def7ec,stroke:#158361,color:#10503e
    classDef failed fill:#fff0eb,stroke:#bc4933,color:#7e291b
    classDef group fill:none,stroke:#70869e
    class cmd start
    class find,ask,kmodel model
    class ver,tnuc,knuc nucleoid
    class conf,jour,env,build,load,bench,host,msg,frozen,turns,stop,dif,disp,tcode,tsub,learn,redo,back,copy,predict,last,yes,no,kcode code
    class srv,attach,tool,kmcp mcp
    class ok done
    class cfail,kfail failed
    class START,SOLVE,TURN,BENCH,CALL,TOOLS,LOOP,ANSWER,LEGEND group
```

In the agentic solver, `src/flow.ts` forwards conductor and workbench events to
`src/reporting/journal.ts`, which writes them through the solver's own
`src/reporting/run-log.ts`, and turns display events into milestones in
`src/reporting/terminal/milestones.ts`. The three turns, the 5 repeats, the 3600
seconds and the 60 seconds of a Nucleoid run are settings in
`agentic/arc.config.json`, and the 60 requests are the `steps` in the agent's
file, `agentic/agent/agents/solver.md`.

Before the workbench opens, `src/flow.ts` lets `src/data/search.ts` find the
datasets that are most like the training pairs, through the package
[`decision-search`](decision-search/README.md). The first request asks for
each dataset whether it is relevant, the second which of the ten most relevant
is the closest. The flow lists the datasets found, the log keeps them, and
`examples` puts them first. The decision model and the 5 datasets are settings
too, and `"search": null` leaves the step out. See
[the search](agentic/README.md#the-search).

A harness's turn ends when the agent calls no more tools, when `submit` is
accepted or when 5 calls in a row have brought
[nothing new](agentic/README.md#circles), whichever comes first. After such
repeats, `src/conductor/harness.ts` closes the harness, empties the workbench and
opens the harness again, so that the next turn starts from scratch in a new
session. OpenCode reports a request's usage only after
its calls, so after an accepted `submit`, `src/conductor/harness.ts` waits for
the usage of the request that submitted, at most five seconds, and the run's
totals include it. Pi and Qwen Code have reported it by then.
`src/conductor/worker.ts`, in the harness's thread, then interrupts the session
before it closes the harness. That cuts off a request that is under way, which
the totals leave out, and leaves no unfinished session in the harness's home. A
thread that has not ended after five more seconds is ended. The harness is
closed the same way after the third turn and after a failed one, when no turn
is under way. The 3600 seconds and a stop from within end the thread at once,
and its session stays unfinished.

The loop is the same for every harness, because the workbench keeps it:
`src/workbench/loop.ts` says which step is open, and
`src/workbench/attempts.ts` counts what has failed. The 3 sets of instances and
the 3 declarations are the setting `workbench.retries`, and the one synthesized
pair is `workbench.synthesis.minimum`. A different declaration has to wait until
a failed grid has no set of instances left. When the third one has failed in
training too, the declaration with the fewest wrong states comes back with its
instances, and the submission then has to override the open checks. When no
training pair is left to synthesize, the test input opens without one. See
[the loop](agentic/README.md#the-loop).

With `--no-loop`, or `workbench.loop` set to `false`, the workbench leaves the
loop out, again for every harness: a tool's answer follows directly, nothing is
counted, a synthesized pair is optional, and only `submit` waits for the other
steps. The agent then reads `agentic/agent/agents/solver-without-loop.md`.

With `--reasoning`, or the conductor's option `reasoning` set to `true`, the model
reasons before it answers a request. The steps stay the same. `src/flow.ts` turns
the reasoning into milestones as it arrives and does not forward it to the
journal, so the terminal shows it and the log does not keep it. See
[reasoning](agentic/README.md#reasoning).

The workbench separates a grid only when the agent calls `components`, and
`synthesize` runs Nucleoid only for a call that constructs the copies.
`examples` returns the datasets with random [names](agentic/README.md#kind-names)
for their kinds, which `src/data/library.ts` draws once a run.
Checking the result of `execute` can take further Nucleoid runs: for a
training object whose output state disagrees with its cells,
`src/workbench/findings.ts` runs the pair again with the object under
[other kinds](agentic/README.md#kinds), and the answer lists the kinds that
explain the object or, when no kind explains any object of the pair, says
that none does. See [the workbench](agentic/README.md#the-workbench) for its
individual steps.

`src/flow.ts` opens the MCP server, `src/workbench/server.ts`, right before
the conductor starts and closes it when the conductor is done, also after a
failure. The server keeps no session, so every request stands alone. It
refuses a request with an `Origin` header (403), a wrong token (401), another
path (404), another method than `POST` (405) or a body that is not JSON (400).
A tool call that the workbench refuses is still an ordinary MCP result: one
text item, whose JSON says `ok: false`.

The model sees the tools as `arc_<tool>`, and in Qwen Code as
`mcp__arc__<tool>`. The harness takes the server's URL and token from
`ARC_WORKBENCH_URL` and `ARC_WORKBENCH_TOKEN`. With the
[conductor](agentic/README.md#conductors) `attach`, any other MCP client, such
as another coding agent, does the agent's work: the run starts no harness,
sends no messages and has one turn.

`--print-config` and `--print-tools` print, open no log and exit with `0`.

#### Printable version

The two diagrams above are the source of [process.pdf](process.pdf), one
page for each version. To regenerate it, run this in `arc/` in PowerShell 7,
with Mermaid CLI 11.12.0, Chromium and PyMuPDF installed locally:

```powershell
$fence = '(?ms)^```mermaid[ \t]*\r?\n(.*?)^```[ \t]*\r?$'
$charts = [regex]::Matches((Get-Content -Raw -Encoding utf8 README.md), $fence)
if ($charts.Count -ne 2) { throw 'Expected two Mermaid diagrams.' }
$pages = foreach ($index in 0..1) {
  $page = Join-Path ([IO.Path]::GetTempPath()) "process-$index.pdf"
  $charts[$index].Groups[1].Value |
    mmdc -i - -o $page --pdfFit --width 1240 | Out-Host
  if ($LASTEXITCODE) { throw "Mermaid CLI drew no page for diagram $index." }
  $page
}
python -m pymupdf join -output process.pdf $pages
Remove-Item $pages
```

In the sources, longer arrows and invisible links (`~~~`) only set where the
parts stand on the page.

#### Analysis

##### 1. Find patterns and Represent in `nuc` lang

The LLM finds pattern for given training input and output data and creates declarations in `nuc` lang.
The class declaration goes in `class_declaration`, a string, and
`declarations` holds the declarations that follow it.
It also infers the `output_canvas` from the training pairs. This example
and the corner below come from `dataset.core.json`:

```json
{
  "class_declaration": "class Object(kind: str = 'default', x: int, y: int, width: int, height: int, orientation: int, volume: int, vertex_color: int, vertical_segment_color: int, horizontal_segment_color: int):\n    this.kind is kind\n    this.x is x\n    this.y is y\n    this.width is width\n    this.height is height\n    this.orientation is orientation\n    this.volume is volume\n    this.vertex_color is vertex_color\n    this.vertical_segment_color is vertical_segment_color\n    this.horizontal_segment_color is horizontal_segment_color",
  "declarations": [
    "if $Object.kind is l6747 and $Object.vertex_color is 9 and $Object.vertical_segment_color is 9 and $Object.horizontal_segment_color is 9:\n    $Object.marker_color is 4\n    $Object.x is $Object.x@first - 1 if $Object.orientation > 180 else $Object.x@first\n    $Object.y is $Object.y@first - 1 if $Object.orientation < 90 or $Object.orientation > 270 else $Object.y@first\n    $Object.width is $Object.width@first + 1\n    $Object.height is $Object.height@first + 1\n    $Object.volume is $Object.volume@first + 1",
    "if $Object.kind is unknown:\n    $Object.volume is 0"
  ],
  "output_canvas": "EXACT"
}
```

##### 2. Initialize Nucleoid session

Nucleoid session is initialized with the declarations in order to use for identified instances later on.

Every `nucleoid.run` call in `static\src\learning.ts` and
`static\src\prediction.ts` starts its program with two declarations of the
canvas's size, ahead of the declarations and implementations. For the first
pair of `dataset.core.json`:

```nuc
canvas_width = 8

canvas_height = 8
```

Their values are the column and row counts of the training pair's
`input_matrix`, or of the test input during visualization. Declarations read
the canvas size from these variables, as
`$Object.height is canvas_height - $Object.y@first` in `dataset.d037b0a7.json` does, so
no class takes it as a parameter and no implementation passes it. They are
variables, not object properties, so the input and output states and `Object[:]`
do not include them. A class parameter of the same name still shadows them
inside its constructor.

##### 3. Extract instances

Based on declarations in `nuc` lang, the LLM extracts instances.
`input_matrix` and `output_matrix` remain the complete world canvases.
Each instance matrix keeps the full canvas of its pair's input or output
matrix: the object's cells stay at their canvas coordinates and every other
cell is `0`, as in the [instruction datasets](#instruction-datasets).
Native snapshots record `id`, `kind`, `x`, `y`, `width`, `height`,
`orientation`, `volume` and the object's descriptive properties. `kind`
identifies the shape with a short name such as `l6747`.
Only `dataset.3aa6fb7a.json`, `dataset.dae9d2b5.json` and
`dataset.fafffa47.json` also store `input_x`, `output_x`, `input_y`,
`output_y`, `input_orientation` and `output_orientation` on each instance.
These repeat the zero-based position and numeric angle from each state.
Core, extension and line keep each object's orientation, while a curve
point's rim turns it into a V, as the convention below describes.
Matrices already follow the canvas axes; composition does not rotate them.

Angles run clockwise from north: `N = 0`, `NE = 45`, `E = 90`, `SE = 135`,
`S = 180`, `SW = 225`, `W = 270`, and `NW = 315`. Every instruction dataset
gives each input and output state the direction its own shape points, by the
first of these rules that applies:

- A straight line of two or more cells points toward its head, an end cell
  with a color of its own, so a row of `x` cells that ends in a `y` cell on
  the right is 90. A line without a head takes its axis: vertical is 0,
  horizontal 90, the diagonal that rises to the right 45, and the one that
  falls to the right 135.
- A corner, a full edge row and a full edge column of its box, points toward
  the box corner where they meet: 45 at the top right, 135 at the bottom
  right, 225 at the bottom left, and 315 at the top left. A one-color corner
  keeps that direction with a marker of another color inside its box or just
  beyond its vertex.
- A chevron, a vertex cell with two equal diagonal arms on one side, points
  toward its vertex, so a V whose arms go up is 180.
- A point, a block, a pattern, or a group of scattered cells is 0.

An object that vanishes keeps its orientation, and a rule that turns an
object adds its clockwise turn, as in `($Object.orientation@first + 180) % 360`.
Wherever an output's shape points another way, a class-level rule sets its
orientation, as `$Object.orientation is 90` does for the rows that
`dataset.a85d4709.json` paints. A line in `dataset.line.json` points toward its
color-8 endpoint, so it needs no separate endpoint property.

| Dataset | Descriptive properties |
| --- | --- |
| Core and extension | `vertex_color`, `vertical_segment_color`, `horizontal_segment_color`, `marker_color` |
| Line | `extension_direction` |
| Curve | `vertex_color`, `rim_color` |

Color properties are categorical grid colors, not segment lengths or coordinates.

Every instance has `input_value` before the class rules and `output_value`
after them. After the canvas variables, run the class and one implementation
for the input snapshot. For the output snapshots, run the class, all rules
and the pair's implementations together, followed by `Object[:]`.
Line `extension_direction` and curve `rim_color` are created
by those rules and are absent from their input snapshots rather than filled
with artificial defaults.

The input mask holds the cells. The input snapshot's `x` and `y` give the
nonzero bounding box's origin, `width` and `height` its column and row
counts, and `volume` the input shape's number of nonzero cells. For drawn
objects in the shared genesis examples, the rules place the output state's
`x` and `y` at the output bounding box's origin, set `width` and `height` to
its size, and set `volume` to the output shape's number of nonzero cells.
In `dataset.core.json`, adding the exterior marker grows the corner from
2 by 2 to 3 by 3: the rule subtracts one from the x origin for orientation
225 or 315, and from the y origin for orientation 45 or 315.
The other origins are unchanged.
For lines, the rules subtract one from x when `extension_direction` is `left`,
or from y when it is `up`, and add one to `width` for a horizontal line or to
`height` for a vertical one; extensions to the right or down keep the input
origin. For curves, the rules subtract one from x for either vertex color, and
from y only for a color-4 point, whose rim grows above it, and grow the point
from 1 by 1 to 3 by 2.
These offsets are already applied in the output snapshot's `x` and `y`;
do not apply them a second time during placement.
The inner markers in `dataset.extension.json` change neither the
bounding-box origin nor the corner's 3 by 3 size, though each adds one cell to
its `volume`.

```json
{
  "instances": [
    {
      "instance_name": "o7e96305711c2",
      "input_instance_matrix": [
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 9, 0],
        [0, 0, 0, 0, 0, 9, 9, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0]
      ],
      "output_instance_matrix": [
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 9, 0],
        [0, 0, 0, 0, 0, 9, 9, 0],
        [0, 0, 0, 0, 0, 0, 0, 4],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0]
      ]
    }
  ]
}
```

After `learning.instances` extracts a pair's instances, `analyzer.synthesize`
creates three more training pairs from them, one per synthesis, without an LLM
call. Each synthesis turns every instance clockwise by `+90` degrees and moves
it by an offset:

1. `+90` degrees, x `+1`, y `+1`
2. `+90` degrees, x `-1`, y `+1`
3. `+90` degrees, x `-1`, y `-1`

An instance whose object, its input object or its output object when the input
is empty, is a single pixel is not synthesized, and a training pair without
other instances gains no synthesized pairs.

An instance's input and output objects turn together about its input object's
bounding box, which keeps its top-left corner, so the input object moves to its
position plus the offset, and the output object keeps its place relative to
the input object, turned with it. A marker beyond a corner's vertex in
`dataset.core.json` stays beyond the turned vertex, and a line in
`dataset.line.json` still grows at its turned tail, so the rules of both
datasets give each synthesized output the box it is drawn in. A rule that does
not turn with its object disagrees with the synthesized output instead. The
curve rim, which always grows above or below its point, is such a rule, but
the points of `dataset.curve.json` are single pixels, so they are not
synthesized. An instance
whose input is empty turns about its output object, and an object without
cells stays an all-zero grid. Turning swaps an object's row and column counts.

A synthesized pair holds one instance per synthesized extracted instance, in
the same order, each turned and moved by the pair's synthesis. `Matrix.draw`
draws each turned object on a grid of its source matrix's size that grows left,
up, right, or down to hold it, and every grid of the pair is then drawn on one
frame that covers them all, so they line up. The frame starts at its top-left
cell, so positions in a synthesized pair are never negative, and a pair whose
objects reach past an edge of the source canvas is larger than its source pair.
These grids are the instances' `input_instance_matrix` and
`output_instance_matrix`. The pair's `input_matrix` merges its input grids, and
its `output_matrix` merges its output grids under the output canvas, so `FIT`
crops it. Turned objects that land on the same cell overlap there, and the
later one wins in the merge, as in `Matrix.merge`. Each instance records its
synthesis. For x `-1` and y `+1`, in a grid of 3 rows and 4 columns, a vertical
domino at the left edge, with a marker right of its bottom cell, turns into a
horizontal domino with the marker below its left cell, growing the frame one
column left and one row down, and a horizontal domino in the top-right corner
turns vertical and moves one column left and one row down:

```json
{
  "input_matrix": [
    [0, 0, 0, 0, 0],
    [0, 0, 7, 0, 0],
    [5, 5, 7, 0, 0],
    [0, 0, 0, 0, 0]
  ],
  "output_matrix": [
    [0, 0, 0, 0, 0],
    [0, 0, 7, 0, 0],
    [5, 5, 7, 0, 0],
    [1, 0, 0, 0, 0]
  ],
  "instances": [
    {
      "input_instance_matrix": [
        [0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0],
        [5, 5, 0, 0, 0],
        [0, 0, 0, 0, 0]
      ],
      "output_instance_matrix": [
        [0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0],
        [5, 5, 0, 0, 0],
        [1, 0, 0, 0, 0]
      ],
      "synthesis": {
        "source": "o000000000000",
        "rotation": 90,
        "offset": { "x": -1, "y": 1 }
      }
    },
    {
      "input_instance_matrix": [
        [0, 0, 0, 0, 0],
        [0, 0, 7, 0, 0],
        [0, 0, 7, 0, 0],
        [0, 0, 0, 0, 0]
      ],
      "output_instance_matrix": [
        [0, 0, 0, 0, 0],
        [0, 0, 7, 0, 0],
        [0, 0, 7, 0, 0],
        [0, 0, 0, 0, 0]
      ],
      "synthesis": {
        "source": "o000000000001",
        "rotation": 90,
        "offset": { "x": -1, "y": 1 }
      }
    }
  ]
}
```

The synthesized pairs follow the training pairs in the training dataset, three
for each training pair that has any, in turn, in the order above, and every
later stage treats them as training pairs. Only the analysis synthesizes: the
visualization adds no pairs of its own and reads the synthesized pairs from the
training dataset as training examples, like the others. Instance names stay
consecutive in dataset order. The extracted instances are named before the
synthesis, so it can name each source, and the synthesized instances are named
after every training pair's. The analysis constructs every training pair's
instances first, and each synthesized pair joins the training dataset when its
instances are constructed. Every pair is a Nucleoid world of its own, on its
own canvas, so the objects of one synthesis share a world, and a rule that
relates objects, such as
`Object.filter(other => other.kind is l9100 and other.height > $Object.height)` in
`dataset.9af7a82c.json`, compares them with one another and never with objects
of another pair.

A synthesized instance makes no LLM call. `analyzer.derive` writes its
implementation from its source's: the source's implementation under the
instance's name, with `x`, `y`, `width`, and `height` set to the instance's
located input object and `orientation` turned with it, and every other
argument, such as a color, unchanged. Orientation turns the way the datasets
label it by shape: a shape that the turn leaves unchanged, such as a square,
keeps its orientation, a shape that a half turn leaves unchanged, such
as a bar, counts it modulo 180 degrees, and any other shape modulo 360
degrees, so a corner at 135 turns to 225 and a bar at 90 to 0. The source's
implementation must construct the source by its name and give each of the
five arguments once as `name=<integer>`, or the run fails. A list argument
carries over unchanged too, so a list of cell positions, such as `points` in
`dataset.44f52bb0.json`, still describes the source object. Nucleoid then
evaluates the implementation on the synthesized pair's canvas, as
`learning.instantiate` does.

##### 4. Create instances in Nucleoid session

The LLM also represents identified instances in `nuc` lang. This step is crucial because this completes **knowledge packet**, which contains visual as well as logical representation of the instances.

```json
{
  "instances": [
    {
      "instance_name": "o7e96305711c2",
      "input_instance_matrix": [
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 9, 0],
        [0, 0, 0, 0, 0, 9, 9, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0]
      ],
      "output_instance_matrix": [
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 9, 0],
        [0, 0, 0, 0, 0, 9, 9, 0],
        [0, 0, 0, 0, 0, 0, 0, 4],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0]
      ],
      "implementation": "o7e96305711c2 is Object(kind=l6747, x=5, y=1, width=2, height=2, orientation=135, volume=3, vertex_color=9, vertical_segment_color=9, horizontal_segment_color=9)",
      "input_value": {
        "height": 2,
        "horizontal_segment_color": 9,
        "id": "o7e96305711c2",
        "kind": "l6747",
        "orientation": 135,
        "vertex_color": 9,
        "vertical_segment_color": 9,
        "volume": 3,
        "width": 2,
        "x": 5,
        "y": 1
      },
      "output_value": {
        "height": 3,
        "horizontal_segment_color": 9,
        "id": "o7e96305711c2",
        "kind": "l6747",
        "marker_color": 4,
        "orientation": 135,
        "vertex_color": 9,
        "vertical_segment_color": 9,
        "volume": 4,
        "width": 3,
        "x": 5,
        "y": 1
      }
    }
  ]
}
```

#### Visualization

##### 5. Extract instances from Test Input

This step is slight different then from extracting instances in analysis because now the LLM has to use instances list from previous step as a reference.
Each training instance appears as its full-size `instance_matrix` and its
`instance_crop_matrix`, the nonzero bounding box that `Matrix.crop` cuts from
it, beside its `implementation`, the `x`, `y`, `width`, `height`,
`orientation`, and `volume` of its `input_value`, and the `input_value`
itself. The LLM returns each test object's `instance_crop_matrix` and
full-size `instance_matrix`, and that `instance_matrix` becomes the object's
`input_instance_matrix`. Expected test grids and their dimensions are never
part of prediction requests.

##### 6. Initialize Nucleoid session for test input

In order not to mix up instances with training dataset, new Nucleoid session required, but the same declarations is applied.
Its `canvas_width` and `canvas_height` are the test input's column and row
counts.

##### 7. Create test instances in Nucleoid session

For identified instances, the LLM represents instances in `nuc` lang, this is particularly similar to the step in analysis phase.

##### 8. Visualize output instance

For each input instance in test, the LLM generates output instance since it has all information needed from **knowledge packets**.

Finally, `Matrix.pad` places each output matrix at its output position before
`Matrix.merge` combines the masks. Padding expands the reference canvas when
needed to retain the entire placed matrix, and merging preserves the largest
height and width across its inputs. Zero is transparent; later nonzero cells
win on overlap, as before. An erased output object uses `[[0]]` with an explicit
output position.
`Matrix.frame` then frames the merged result with the inferred
`output_canvas`: `EXACT` keeps the composed canvas, which starts at the test
input's dimensions, and `FIT` crops it to its nonzero bounding box with
`Matrix.crop`. Any other value fails explicitly.

`Matrix.crop(matrix)` returns a new matrix containing the smallest rectangle
around all nonzero cells. All-zero borders are removed from all four sides:
top, bottom, left, and right. Internal zeros and empty rows or columns between
occupied cells are preserved. Empty and all-zero matrices return `[]`. The input
is not modified. Ragged matrices are rejected explicitly.
This standalone utility does not change the full-size instance masks or return
position metadata. Use `Matrix.measure` to retain the original position with
the crop.

`Matrix.measure(matrix)` returns `{ matrix, x, y, width, height, volume }`,
pairing the same tight crop with its zero-based top-left position in the
original matrix, its size, and its volume: `x` is the column, `y` is the row,
`width` is the crop's column count, `height` is its row count, and `volume` is
the number of its nonzero cells. Empty and all-zero matrices return
`{ matrix: [], x: 0, y: 0, width: 0, height: 0, volume: 0 }`. It uses the same
validation as `Matrix.crop` and does not modify the input. For a measured
result, `Matrix.pad(result.matrix, rows, cols, result.x, result.y)` restores
the crop to its original position on a canvas at least as large as the supplied
dimensions.

`Matrix.pad(matrix, rows, cols, left, top)` treats the requested dimensions as
minimums, placing the input at the required zero-based column and row offsets
and filling the remaining cells with zeros. Each dimension grows as needed to
include the entire input and its placement offset instead of rejecting an
undersized reference. It does not center or modify the input. Empty matrices
can be padded to an all-zero canvas. Ragged matrices and negative dimensions or
offsets are still rejected.

`Matrix.silhouette(matrix)` returns a new matrix of the same size in which each
nonzero color is a letter ranked by how often it occurs in that matrix: `A` for
the most frequent color, `B` for the next, and so on, with a tie going to the
color that comes first in reading order. Every `0` stays `0`. It rejects any
cell that is not an integer from 0 to 9, and it does not crop or modify the
input.

`Matrix.rotate_instance(matrix, degrees)` returns a new matrix in which the
instance inside the matrix, all of its nonzero cells, turns clockwise in place
by `degrees`, the direction in which `orientation` counts, so the turn from an
input orientation to an output orientation is their difference. It crops the
matrix to the instance before turning it, so an instance matrix such as
`input_instance_matrix` is passed as it is. The instance's bounding box keeps
the top-left corner that `Matrix.measure` reports, so `x` and `y` stay the
same, and a quarter turn swaps its `width` and `height`. The canvas keeps its
size unless the turned instance needs more room to the right or below, as with
`Matrix.move_instance`. An instance that fills its square grid turns with the
whole grid: each `ed36ccf7` training input, at orientation 0, becomes its
output, at 270, with `Matrix.rotate_instance(input, 270)`. `degrees` must be
an integer multiple of 90.
Negative turns go counterclockwise and whole turns wrap around, so `-90` and
`270` give the same matrix. It rejects any other angle, such as the diagonal
45, and ragged matrices, returns `[]` for an empty matrix and zeros of the
same size for an all-zero one, and does not modify the input.

`Matrix.move_instance(matrix, x, y)` returns a new matrix in which the instance
inside the matrix, all of its nonzero cells, keeps its shape and is pushed by
`x` columns and `y` rows, so its bounding box leaves the position
`Matrix.measure` reports by that offset: `Matrix.move_instance(matrix, 1, 1)`
pushes the instance one cell right and one cell down, and negative offsets push
left or up. It crops the matrix to the instance before pushing it. The cells
left behind become zeros, and the canvas keeps its size unless the pushed
instance needs more room to the right or below. An all-zero matrix has no
instance to push and gives zeros of the same size. It rejects non-integer
offsets, offsets that would push the instance past the left or top edge, and
ragged matrices, and it does not modify the input. Together,
`Matrix.move_instance(Matrix.rotate_instance(matrix, turn), x, y)` turns an
instance in place and then pushes it by an offset.

`Matrix.separate(matrix, connectivity, same_color, gap)` returns one matrix per
group of adjacent nonzero cells, in reading order of each group's first cell.
With the default `connectivity` of `8`, cells that share a side or only a
corner are adjacent; with `4`, only cells that share a side are. Adjacent
nonzero cells join whatever their colors, unless `same_color` is `true`, which
joins only cells of the same color. A `gap` above the default `0` lets cells
join across up to that many cells between them, whatever those cells hold: two
cells join when one is at most `gap + 1` steps from the other, along sides
with `4` and across corners as well with `8`, so a `gap` of `1` keeps a dashed
line in one group. Each group keeps the input's size, with its cells where they
are and zeros everywhere else, like the full-size instance masks, so
`Matrix.merge(...Matrix.separate(matrix))` gives back any matrix with a nonzero
cell. Empty and all-zero matrices return `[]`. It rejects any other
`connectivity`, a `gap` that is not an integer of 0 or more, and ragged
matrices, and it does not modify the input.

The same prediction path replays every training pair before predicting the
held-out input. A training mismatch stops the run. Held-out predictions are
frozen before expected outputs are accessed for scoring. Each object executes
with the learned declarations in a fresh Nucleoid process, so no training
instance state carries into prediction.

##### 9. Compare the result

`agentic` crops the expected test output and the result to their nonzero cells
and compares the two crops, shape included. The composed canvas starts at the
input's size and grows only to hold an object, so a world model cannot always
give an output the blank rows and columns at its edges. They count on neither
side:

- A `0` inside the crop is compared like any other cell.
- The crop does not show where the figure stands in its grid, so the right
  figure in a wrong place counts as a match.
- The terminal shows the two crops, and the run log keeps both grids whole.
- The workbench compares the composed output of a training pair with the
  pair's output in the same way, in its [check](agentic/README.md#checks)
  `output_mismatch`. It compares the input grids whole.

`static` is frozen and still compares the whole grids, so a blank row or column
at an edge counts there.

The run summary displays `Difference` as keycap digit emojis after the expected
and result matrices. Each different, missing, or extra cell adds one to the
score: `0` means an exact match, and higher scores are worse. In `static`, an
extra empty row counts as one shape mismatch.

A run exits with the same score, so a caller can check the exit
status: `0` means an exact match. Exit statuses keep only eight bits, so scores
above 255 exit with `255` instead of wrapping around to `0`. A failed run
prints its error to standard error and exits with `1`.

## Benchmark

![Benchmark](https://github.com/user-attachments/assets/e9d30330-6d4f-461b-9b9e-c8d1b9eccaf5)

This benchmark demonstrates how LLMs respond to different prompting methods for ARC subtasks. Our observations indicate that using natural language prompts often yields inconsistent and unpredictable results, particularly in chain-of-thought (CoT) reasoning. However, switching to 5GL such as `nuc` lang, significantly increases accuracy, with LLM responses approaching deterministic behavior. Notably, `nuc` lang achieves this performance without extensive training requirements. This suggests that structured, high-level programming languages may be more effective for certain types of task prompting in LLMs compared to conventional natural language approaches.

---

**Nucleoid**

![3aa6fb7a_nuc](https://github.com/user-attachments/assets/98c5147e-d1b9-4a09-8c38-0c803d99ea55)


**ChatGPT o-1**

![3aa6fb7a_chatgpt-o1](https://github.com/user-attachments/assets/84febfe8-4c6d-4390-91f0-0bdca35edab0)
