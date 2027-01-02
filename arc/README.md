# nuc-arc

`arc/` is the Bun workspace for two ARC solvers. They share the puzzles in
[`data/`](data/), progress records in [`docs/`](docs/), and one collection of
[instruction datasets](dataset/) with its [grammar](arc.ebnf),
[PDF](dataset.pdf) and [pages](docs/datasets/). See the
[process flow](#process-flow) of each version or the
[printable version](process.pdf).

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

[`web/`](web/README.md) is the website: `bun run web` in `arc/` starts one
dark page at **http://127.0.0.1:2720**. Its search box at the top finds and
browses every puzzle of `data/training/` and, after a switch,
`data/evaluation/`, and marks the solved ones, those with an
[instruction dataset](#instruction-datasets). The page shows a run of
`agentic` while it goes: its Modern mode as animated stages, steps and grids,
and its Terminal mode as the terminal's output. In Modern mode every grid is a
3D board that the mouse turns. The page starts such a run, and so does
`bun run web <id>`. The solvers do not need it: `bun start <id>` runs in a
terminal as before, and the website does not show that run.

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
default. `--puzzles <directory>` reads the puzzle from another folder than
`data/training/`: `bun start 00576224 --puzzles ../data/evaluation` solves a
puzzle of the evaluation folder.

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

One `bun.lock` covers both solvers, the website and the package
`decision-search`, which the install also builds. The checks run across the
solvers, including the shared dataset loader and PDF generator, and across the
website. `NUCLEOID_EXECUTABLE`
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

[`web/`](web/README.md) is the website. It imports nothing from the solvers:
it reads the files in `dataset/`, `data/training/` and `data/evaluation/`
itself, it starts `agentic` as a process, with the command that a terminal
would use, and it reads the [log](#run-logs-and-retries) that this run writes.
No file of a solver names it, so a change to the website reaches no solver.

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
the puzzle list and the secret, then builds the checked-out Nucleoid runtime
once and shares it with one job per puzzle. GitHub Actions' matrix limit is 256
jobs, so puzzles beyond the first 256 run in a second matrix,
`remaining_puzzle`, once the first has ended, up to 512 in all. Each puzzle job installs ARC dependencies from
the frozen Bun lockfile and runs its puzzle once under its own thirty-minute
limit, within a 35-minute job timeout, with at most `ARC_CONCURRENCY` puzzle
jobs (default `5`) running at a time. Change the workflow-level
`env.ARC_CONCURRENCY` to adjust that limit; no timeout depends on how many
puzzles are listed. These are live, paid OpenRouter solver benchmarks, not
automated ARC tests.

The `split` input, **Puzzle set** in the form, picks the puzzles: `training`, the
default, runs the annotated training puzzles that `ARC_PUZZLES` lists, and
`evaluation` runs the puzzles in `data/evaluation/`, by puzzle ID. An evaluation
puzzle's file is copied beside the training puzzles in its own job, since every
version reads its puzzle there. The `puzzles` input, **Puzzles of the set** in
the form, runs `all` of them, the default, or the `first 100`.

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
runs of the two baselines without and with reasoning. The last two run the
agentic solver on the first 100 evaluation puzzles and on all of them:

```powershell
gh workflow run arc.yml
gh workflow run arc.yml -f conductor=pi
gh workflow run arc.yml -f "loop=without loop"
gh workflow run arc.yml -f reasoning=true
gh workflow run arc.yml -f version=llm
gh workflow run arc.yml -f version=llm -f reasoning=true
gh workflow run arc.yml -f version=opencode
gh workflow run arc.yml -f version=opencode -f reasoning=true
gh workflow run arc.yml -f split=evaluation -f "puzzles=first 100"
gh workflow run arc.yml -f split=evaluation
```

The agentic solver allows a run one hour, so the workflow's thirty minutes end
a longer run of it first. When reasoning was
[measured](agentic/README.md#verification), 3 of 12 runs with it on puzzles
without a dataset were still going after thirty minutes. By default, the workflow runs
only annotated puzzles, and in its own run with reasoning the longest took 400 seconds.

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
expire after three days. Logs may contain expected held-out grids and must never
feed back into datasets, prompts, or NUC candidates.

Whenever `/arc-dataset` introduces a new dataset, it also adds that puzzle ID
exactly once to the workflow-level `env.ARC_PUZZLES` list, until the list holds
512 puzzles. Later datasets are written all the same, but the workflow does not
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
the dataset's own `unknown` case gives its point color 0 and no cell, as
[its page](docs/datasets/27a28665.md) describes. The rules of
`dataset.0ca9ddb6.json`, `dataset.c8f0f002.json`, and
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
the user's request. Of all other puzzle datasets only `dataset.27a28665.json`
has one.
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
Some transformations also need, for example, a flat list of colors (`parts`),
coordinate pairs (`points` or `holes`), one such pair (`crossing`) or places
with a color each (`marks`). These are descriptive properties, not pixel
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

### Kinds

This paragraph holds for every dataset whose class takes a `kind`, such as
`dataset.28bf18c6.json`. In all others the rules select the kind. The next
paragraphs describe the selection of many of them, and the
[pages](docs/datasets/) of the rest describe theirs.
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

`dataset.88a62173.json`, of 27-Dec-2026, has a selection that reads the other
objects, as those of `dataset.7b7f7511.json` and `dataset.a740d043.json` do.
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
gap stays `unknown` and is not drawn.

### Validation rules

A dataset has a validation rule only when its transformation depends on an
assumption that a correctly measured object can still break, and
`dataset.a87f7484.json` has two such rules. A validation rule is a class-level
`if` that throws when an input object breaks the assumption. Where the class
takes a `kind`, it opens the `declarations` without a kind guard. Where the
rules select the kind, it follows them, and in most of these datasets, such as
`dataset.1e0a9b12.json`, it tests the kind as well.
For example, a block must reach the edge that its mirror image lies against:

```nuc
if $Object.x + $Object.width@first is not canvas_width:
    throw 'Object {{$Object.id}} must reach the right edge of the canvas'
```

These rules state assumptions of three sorts, with examples for each. The first
is a relation between objects: `dataset.4c4377d9.json` requires a block,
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

Datasets whose rules need no such assumption, the four genesis datasets among
them, have no validation rule. At the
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

`dataset.27a28665.json`, one of these, has a kind validation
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
and another volume or box. The [dataset's page](docs/datasets/27a28665.md) gives
each kind's counts and the measured numbers. In the runs of that day the two
versions matched equally often: in 20 of 20 runs each on `agentic`, and on
`static` in 11 of 17 scored runs with selected kinds against 9 of 14 with named
ones. On `static` the kind validation refused eight descriptions of this
version, and a wrong count passed unrefused in three runs. The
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
that is said to be one piece and is not is refused as well. The
[dataset's page](docs/datasets/746b3537.md) says which mistakes the two rules
find.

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
one color described as one object. A dataset in which every object needs a kind,
such as `dataset.54d9e175.json`, refuses an object without one, as
`dataset.746b3537.json` does.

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

### Spelling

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
`if $Object.kind is l1707:`. Rules that select the kind assign it as a bare word
as well, as in `$Object.kind is l2404` and `$Object.kind is unknown`, and every
branch of a conditional value that selects it is one, as the two in
`dataset.746b3537.json` and the four in `dataset.d4469b4b.json`, which
[NUC 94](../docs/nuc-0094.md) reads. `dataset.995c5fa3.json` takes its kinds
from a table instead, whose values are item words and whose keys need no quotes
either.
Only the default of the `kind` parameter keeps its
quotes, `kind: str = 'default'`: accepted Nucleoid takes only a literal as a
parameter default and rejects the bare `kind: str = default` with
`SyntaxError: Expected a scalar literal parameter default`. The other
exception is the error message that a validation rule or a kind validation
throws, whose text holds spaces and double braces that no bare word can
spell. A dataset whose class takes no `kind` and whose rules throw no message,
such as `dataset.46442a0e.json`, has neither, so its code holds no quote.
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

### Masks and output canvas

Every `input_instance_matrix` has exactly its pair's `input_matrix` row and
column counts, and every `output_instance_matrix` has exactly its pair's
`output_matrix` row and column counts, even when the two canvases differ.
Both masks are rectangular, with the object's cells at their canvas coordinates
and every other cell padded with `0`. For a nonempty mask, the state's `x`
and `y` record its nonzero bounding-box origin, not an offset to apply again.
This framing is separate from `output_canvas`'s final composition mode.

Each dataset also sets `output_canvas`, how its output matrices are framed.
`EXACT` outputs keep the input matrix's dimensions, while `FIT` outputs are
cropped to the nonzero bounding box of their content. A dataset with an output
smaller than its input, such as `dataset.746b3537.json`, is `FIT`, because the
canvas of `EXACT` is at least as large as the input. `dataset.9af7a82c.json` is
`FIT` as well, because its histograms reach all four edges of each output. Every
other dataset is `EXACT`. Each output of `dataset.0520fde7.json`,
`dataset.1b2d62fb.json`, `dataset.2dee498d.json`, `dataset.3428a4f5.json`,
`dataset.6430c8c4.json`, `dataset.94f9d214.json`, `dataset.99b1bc43.json`,
`dataset.a87f7484.json`, `dataset.ce4f8723.json`, `dataset.cf98881b.json`,
`dataset.f2829549.json` and `dataset.fafffa47.json` is one panel of its input,
and each output of `dataset.75b8110e.json` and `dataset.88a62173.json` one
quarter. `FIT` frames these only when the drawn cells reach all four edges of
the panel or the quarter, as their pages describe. Each output of
`dataset.234bbc79.json` keeps the rows of its input, so `FIT` frames it only
when the closed chain reaches both the top row and the bottom row. Each output
of `dataset.bc1d5164.json` is 3 by 3, so `FIT` frames it only when the closed
figures reach all four of its edges. The outputs of `dataset.ff28f65a.json` are
3 by 3 as well, and only four or five cells reach all four edges. Those of
`dataset.d10ecb37.json` are 2 by 2, and their three or four cells always reach
all four edges. Each output of `dataset.77fdfe62.json` is the field inside a
frame of lines, so `FIT` frames it only when the picture reaches all four edges
of the field.

### PDF and pages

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

Each puzzle dataset has a page of its own in [`docs/datasets/`](docs/datasets/),
named after its puzzle, such as [`017c7c7b`](docs/datasets/017c7c7b.md). It
describes the pairs, the objects, the class, the rules and the choices behind
them. The genesis datasets have none: this section describes them above.

## ARC dataset command

Run `/arc-dataset [<puzzle-id>] [--continuous <true|false>] [--strategy-policy <absolute-json-path>]`
to take one training puzzle after another through the workflow in its
[skill](../.claude/skills/arc-dataset/SKILL.md), from the dataset to the commit.
One puzzle is one round:

1. The [arc-dataset](../.claude/agents/arc-dataset.agent.md) agent writes the
   puzzle's instruction dataset and its [page](docs/datasets/), using any
   dataset in `dataset` as a reference, and regenerates
   [`dataset.pdf`](dataset.pdf). It designs with gestalt perception: it starts
   from the big picture, each grid's figures and their relations, writes
   declarative statements at that level, and goes down to single cells only when
   the big picture cannot express what the training pairs show. It prefers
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
   and pushes it: the dataset, its page, the regenerated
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
`dataset/`, `arc.ebnf` and the same Nucleoid executable, and `--puzzles`
gives `agentic` another puzzle folder for a run. The expected test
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
        load["CODE · <b>puzzles.load</b><br/>data/training/&lt;id&gt;.json, or<br/>in the --puzzles folder:<br/>all training pairs,<br/>the first test pair"]
        ver[["NUCLEOID<br/><b>runtime.version</b>"]]
        find("MODEL · <b>Flow.findRelated</b><br/>Asks a decision model which datasets are like the training pairs, and lists all with a relevance of at least 50%, the closest first. If that fails, the run goes on without them")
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
        kmodel("MODEL · One request,<br/>repeated when it fails.<br/>The search makes up to two")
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
each dataset whether it is relevant, and every one with a relevance of at least
50% is found. The second asks which of them is the closest. The flow lists the
datasets found, the log keeps them, and `examples` puts them first. The decision
model, the 50% and a highest number of datasets are settings too, and
`"search": null` leaves the step out. See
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
