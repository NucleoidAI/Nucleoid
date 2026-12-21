# nuc-arc

An ARC solver whose flow is managed by an agent.

The program does not decide which step comes next. The order of the steps
belongs to an [OpenCode](https://opencode.ai) agent:

- **Generalize.** The agent states a world model: the Nucleoid class `Object`
  and declarative rules over `$Object`.
- **Figure out instances.** It names the objects of every training pair and
  of the test input, each with the statement that constructs it.
- **Apply.** Nucleoid runs the rules over those objects. The agent draws the
  test objects as their output states describe them, and the program
  composes the prediction.

Between learning and predicting, the agent can also **synthesize**: the
workbench moves and turns the objects of a training pair, and the agent
applies its world model to those copies as it will to the test input.

The program itself calls no model. It offers a **workbench**: tools that hold
the puzzle, run Nucleoid, measure, check, synthesize and compose. The agent
decides which tool to use next, reads what does not agree with the puzzle yet,
and goes back as far as it needs to. Its few-shot examples are the
[instruction datasets](#instruction-datasets), which the model has in its
context from the start.

See [how a run goes](#how-a-run-goes) for the control-flow diagram and its
[printable PDF](process.pdf).

The solver before this one ran a fixed pipeline, which the program managed
step by step. The Git history keeps it and its typed rewrite, `arc2`, for
example in commit `b0879ccd`.

## Run

```sh
bun install
cargo build                       # in the repository root: target/debug/nucleoid
bun start 25ff71a9                # solve one puzzle
```

A run needs Node 24.11.1 or newer and an OpenRouter key. OpenCode is a package
of this project, `@opencode/sdk`, so no `opencode` program has to be
installed. With it, `bun install` fills `node_modules` with about 430 MB.
**Every run calls a paid model**, as many times as the agent takes steps.

| Command                                                 | What it does                                                |
| ------------------------------------------------------- | ----------------------------------------------------------- |
| `bun start [puzzle_id] [options]`                       | Solves one puzzle; without an ID, the configured one        |
| `bun start --print-config`                              | Prints the resolved configuration and exits                 |
| `bun start --print-tools`                               | Prints the tools as the agent is told them, and exits       |
| `bun run dataset:pdf [--output <file>]`                 | Writes `dataset.pdf` from the instruction datasets          |
| `bun run typecheck` · `bun run lint` · `bun run format` | `tsc --noEmit` · ESLint and Prettier check · Prettier write |

| Option                    | Meaning                                                           |
| ------------------------- | ----------------------------------------------------------------- |
| `--config <file>`         | Another configuration file than `arc.config.json`                 |
| `--model <provider/name>` | Another model, as OpenCode names it                               |
| `--agent <name>`          | Another agent file from `agent/agents/`                           |
| `--only-puzzle-dataset`   | Takes the genesis examples and the puzzle's own, not all of them  |

`bun start` exits with the number of cells in which the result differs from
the expected output, at most 255, so `0` is an exact match. A run that fails
prints a failure box and exits with `1`: the agent never submitted, ran out
of time, or its model could not be reached.

### Environment

| Variable              | Meaning                                                          |
| --------------------- | ---------------------------------------------------------------- |
| `OPENROUTER_API_KEY`  | The key OpenCode sends to OpenRouter                             |
| `NUCLEOID_EXECUTABLE` | The Nucleoid executable, instead of the configured one           |
| `DOTENV_CONFIG_PATH`  | The one environment file to read, instead of the configured ones |

Environment files are read in the configured order, by default only `.env`
in this directory.

### Files

A run reads the puzzles (`data/training`), the
[instruction datasets](#instruction-datasets) (`src/dataset`) and their
grammar ([`arc.ebnf`](arc.ebnf)). It writes only `logs/<puzzle_id>.log.json`
and OpenCode's own home, `.opencode-home/`.

### Several puzzles at once

`run-puzzles.ps1` solves several puzzles at the same time, with Windows
PowerShell 5 or PowerShell 7. From the repository root:

```powershell
powershell -NoProfile -File .\arc\run-puzzles.ps1
```

Use `pwsh` instead of `powershell` for PowerShell 7.

The script starts `3aa6fb7a`, `0ca9ddb6`, `e9afcf9a`, `6fa7a44f`, `d631b094`
and `d037b0a7` concurrently, with the same setup as `bun start`. These are
live, paid model calls.

Each puzzle's standard output and standard error go to separate files in a
new `logs/batch-*` directory. After all runs finish, a table shows each
puzzle's result, exit code and elapsed seconds. `PASS` means an exact grid
match; `FAIL` means a mismatch or an error; `NOT RUN` means the process could
not start. A failed puzzle does not cancel the others. The script exits with
`0` only when every puzzle passes, and otherwise with `1`.

### GitHub Actions reporting

The **ARC Benchmark** workflow in `.github\workflows\arc.yml` runs manually
from the repository's Actions tab. Configure the repository Actions secret
`OPENROUTER_API_KEY` before dispatching it; do not upload an environment file.
The workflow disables environment-file loading. Its `build` job checks the
secret and the puzzle list, then builds the checked-out Nucleoid runtime once
and shares it with one `puzzle` job per entry of `ARC_PUZZLES`, up to 256,
GitHub Actions' matrix limit. Each puzzle job sets up Node.js 24, installs the
ARC dependencies from the frozen Bun lockfile and runs its puzzle once under
its own thirty-minute limit, within a 35-minute job timeout, with at most
`ARC_CONCURRENCY` puzzle jobs (default `5`) running at a time. Change the
workflow-level `env.ARC_CONCURRENCY` to adjust that limit; no timeout depends
on how many puzzles are listed. These are live, paid OpenRouter solver
benchmarks, not automated ARC tests.

After every puzzle job ends, the `report` job publishes a run summary with a
table of each puzzle's result, exit code, and elapsed seconds. `PASS` means
exact grid equality, including shape; `FAIL`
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
exactly once to the workflow-level `env.ARC_PUZZLES` list. Dataset and
agent-configuration changes alone do not dispatch the workflow. If `/arc-purposal` withdraws a candidate dataset,
it also removes only the reporting entry that invocation added.

## How a run goes

[Download the terminal milestones (PDF)](process.pdf). Each card shows a
heading or line from the terminal and what appears with it. Square brackets
stand for values from the run; `│` separates panels in the same box or
columns in a table. Arrows mark display order when the steps apply.
Elsewhere the cards can appear and repeat as events arrive.

```mermaid
---
title: Nucleoid ARC · Terminal milestones
config:
  theme: base
  fontFamily: Arial
  htmlLabels: false
  themeVariables:
    fontSize: 19px
    primaryColor: "#ffffff"
    primaryTextColor: "#182b3d"
    primaryBorderColor: "#8da3b8"
    lineColor: "#41566a"
    clusterBkg: "#f3f6f9"
    clusterBorder: "#a9bacb"
    edgeLabelBackground: "#ffffff"
  themeCSS: |
    .flowchartTitleText { font-size: 36px; font-weight: bold; fill: #182b3d; }
    .node .label .text-outer-tspan:first-child .text-inner-tspan {
      font-weight: bold;
    }
    .edgeLabel rect { opacity: 1; }
  flowchart:
    curve: linear
    diagramPadding: 24
    nodeSpacing: 18
    rankSpacing: 18
    wrappingWidth: 360
    subGraphTitleMargin:
      top: 8
      bottom: 12
---
flowchart TB
  subgraph opening["At the start"]
    direction LR
    start("Nucleoid - Logic Language<br/>for World Models<br/>Inspired by Nature<br/>Generalize / Instantiate / Apply<br/>Version [version]<br/>Run time (UTC) [time]<br/>Puzzle [id]<br/>Agent [runner] · [name] · [model]<br/>Training: each Train [pair]<br/>Input │ Output<br/>Test input: its own grid")
    separated("Separating the test input · [count] components<br/>If enabled<br/>Components box:<br/>Test input │ Component [n] │ …")
    context("[count] examples in the model's context<br/>Only when examples are supplied in context")
    start --> separated --> context
  end

  subgraph live["As events arrive"]
    direction TB

    %% Invisible links in this group arrange reference cards, not calls.
    subgraph sections["Section displays"]
      direction LR
      subgraph study[" "]
        direction TB
        study_heading("STUDY<br/>Read the puzzle, the examples<br/>and the grammar"):::heading
        puzzle_read("Reading the puzzle<br/>Read again before setting test objects")
        list("Listing the examples · [count] examples")
        example("Reading example [id]<br/>or Reading the world model of example [id]")
        grammar("Reading the grammar")
        study_heading ~~~ puzzle_read ~~~ list ~~~ example ~~~ grammar
      end
      subgraph learn[" "]
        direction TB
        learn_heading("LEARN<br/>Generalize the world model<br/>and figure out the training objects"):::heading
        world("World model · Revision [revision]<br/>· Output canvas [canvas]<br/>Code box: class declaration, then declarations")
        train("Figuring out Train [pair] · [count] objects<br/>Train [pair] box: Input │ Output<br/>Each [object] box:<br/>Input crop │ Output crop │<br/>Implementation │ Input state<br/>Train [pair] · Open checks, if any<br/>check │ at │ expected │ found")
        learn_heading ~~~ world ~~~ train
      end
      subgraph predict[" "]
        direction TB
        predict_heading("PREDICT<br/>Apply the world model to the test input"):::heading
        components("Separating the test input · [count] components<br/>On a components call<br/>Test input box:<br/>Input │ Component │ …")
        test("Figuring out the test input · [count] objects<br/>Test input: its own grid<br/>Each [object] box:<br/>Input crop │ Implementation │ Input state<br/>Test · Open checks, if any<br/>check │ at │ expected │ found")
        output("Rendering the output object · [object]<br/>[object] box:<br/>Input │ Output state │ Output<br/>[object] · Open checks, if any<br/>check │ at │ expected │ found")
        predict_heading ~~~ components ~~~ test ~~~ output
      end
      study ~~~ learn ~~~ predict
    end

    subgraph both["In LEARN or PREDICT"]
      direction LR
      states("[place] · Output states<br/>[place]: Train [pair], Train, or Test<br/>One table: id │ state properties<br/>Leading pair column if several training pairs<br/>[place] · Open checks, if any<br/>check │ at │ expected │ found")
    end

    subgraph details["Conditional displays"]
      direction LR
      subgraph synthesis["Optional in LEARN"]
        direction TB
        copies("Synthesizing Train [pair] · [count] copies<br/>· moved [distance and direction],<br/>turned [degrees]° when applicable,<br/>or · unchanged<br/>Synthesized · Train [pair] box:<br/>Input │ Synthesized input<br/>Titles add · Variation [n] after the first")
        copies_run("Figuring out Synthesized · Train [pair]<br/>· [count] copies<br/>Each [copy] box:<br/>Input crop │ Implementation │ Input state<br/>Synthesized · Train [pair] · Output states<br/>One table: id │ state properties")
        copy("Rendering the output object · [copy]<br/>Synthesized · Train [pair] · [copy] box:<br/>Input │ Output state │ Output<br/>If rejected: [copy] · Rejected table<br/>check │ at │ expected │ found<br/>Synthesized [copy] rejected · its drawing<br/>does not match its output state · continuing")
        pair("Synthesized · Train [pair]<br/>Box: Input │ Output<br/>Both merged from validated copies<br/>Then: [validated] of [total] copies validated<br/>If none are kept: kept no copy · continuing")
        copies --> copies_run
        copies_run -->|"Per drawing"| copy
        copies_run -->|"No drawings needed"| pair
        copy -->|"No drawings left"| pair
      end
      subgraph any_section["In the current section"]
        direction TB
        status("Reading the status")
        refused("Refused [tool] · [error]<br/>Adds · repeated when marked as a repeat<br/>Nucleoid code box if a diagnostic exists<br/>Issues table for other issues:<br/>check │ at │ expected │ found<br/>Shapes box, one row per shape issue:<br/>Expected · [path] │ Found · [path]"):::warning
        repeated("Repeated [tool] · nothing changed<br/>After a repeated accepted call"):::note
        status ~~~ refused ~~~ repeated
      end
      synthesis ~~~ any_section
    end

    subgraph notices["Notes and alerts"]
      direction LR
      subgraph messages[" "]
        direction TB
        waiting("Waiting for an agent at [address]<br/>Authorization: Bearer [token]<br/>Only when waiting for a client"):::note
        turn("Agent turn [turn]"):::note
        remark("Agent [remark]<br/>Up to 12 nonblank lines<br/>If more: … [count] more lines"):::note
        usage("Model usage<br/>[input] input / [output] output tokens<br/>After input: ([cached] cached), if any<br/>After output: / [reasoning] reasoning, if any"):::note
        waiting ~~~ turn ~~~ remark ~~~ usage
      end
      subgraph alerts[" "]
        direction TB
        tool_failed("Tool call [tool] failed · [first error line]"):::warning
        retrying("Model request failed · [first error line]<br/>· attempt [attempt]"):::warning
        stuck("Tool call [tool] repeated<br/>· refused [count] times or<br/>[count] times without a change<br/>· ending the turn"):::warning
        unfinished("Agent turn [turn] ended without<br/>a prediction · continuing"):::warning
        tool_failed ~~~ retrying ~~~ stuck ~~~ unfinished
      end
      messages ~~~ alerts
    end
    sections ~~~ both ~~~ details ~~~ notices
  end

  subgraph finish["When scored"]
    direction LR
    compare("COMPARE<br/>Expected and predicted canvases<br/>One box: Expected │ Result")
    summary("Run complete<br/>EXACT MATCH or MISMATCH<br/>Difference [cells]<br/>Elapsed [time]<br/>Tool calls [count]<br/>Tokens [input] input / [output] output, if known<br/>· $[cost], if positive and reported")
    compare --> summary
  end

  opening --> live
  live -->|"On accepted submission"| submitted("Composing [count] output objects<br/>Output │ Output │ …<br/>One panel per drawing in one box<br/>If open checks were allowed:<br/>Submitted with open checks<br/>Submission · Open checks table<br/>check │ at │ expected │ found")
  submitted --> finish
  live -->|"On failure at any point"| failed("Run failed<br/>Error details in a failure box")

  classDef heading fill:#eaf4fb,stroke:#2675a5,color:#182b3d;
  classDef note fill:#f4f7fa,stroke:#8da3b8,color:#182b3d;
  classDef warning fill:#fff7e6,stroke:#997542,color:#182b3d;
  classDef failure fill:#fdf0f2,stroke:#a54051,color:#632736;
  class start,submitted,compare,summary heading;
  class context note;
  class failed failure;
  style live fill:#ffffff,stroke:#a9bacb
  style study fill:none,stroke:none
  style learn fill:none,stroke:none
  style predict fill:none,stroke:none
  style messages fill:none,stroke:none
  style alerts fill:none,stroke:none
```

- **Display and order.** The titles and contents come from
  [`milestones.ts`](src/reporting/terminal/milestones.ts) and its
  [`terminal.ts`](src/reporting/terminal/terminal.ts) display helpers.
  [`flow.ts`](src/flow.ts) opens or reopens a numbered section on a change
  of work. Status and refusals stay in the current section, or open Study
  if there is none. The reading steps print just their lines, not the data
  read. Listing and reading examples appear when requested. Notes and
  alerts are unnumbered; the repeat alert follows an accepted call's display.
- **Test input separation.** [`progress.ts`](src/workbench/progress.ts)
  separates the test input at startup when enabled, and
  [`workbench.ts`](src/workbench/workbench.ts) reports it to `flow.ts`.
  [`tools/study.ts`](src/workbench/tools/study.ts) can separate that same
  grid on a `components` call, shown in Predict. That tool refuses requests
  for training grids or outputs.
- **Inside a box.** Panels share a row unless the terminal is too narrow.
  A wide `Train [pair]` preview gets its own box. State panels print the
  object's properties, with a matrix for its grid when present; `Input
  state`, `Output state` and composed `Output` panels can append an
  orientation. `Open checks` is an optional table below a step, not a step
  of its own: `check │ at │ expected │ found`. Shape rows belong to the
  refusal; other issues go in `Issues`.
- **Synthesized displays.** The box names add `· Variation [n]` after
  the first variation. The pair appears as soon as no copy needs a
  drawing: after the output states if no drawing is needed, or after the
  last drawing. A rejected copy gets its own table and alert and is not
  included in the pair.
- **Prediction handoff.** The agent reads `puzzle` again before setting
  test objects. [`tools/study.ts`](src/workbench/tools/study.ts) returns the
  original pairs and the current kept synthesis pairs to the agent.
  `flow.ts` still shows the same `Reading the puzzle` step in Study without
  printing the grids again.
- **End of a run.** `COMPARE` and `Run complete` follow a scored
  submission. `arc.ts` can show `Run failed` even before the header or
  after `Run complete` if saving the run fails. A failed run exits with 1;
  otherwise the exit status is the difference capped at 255.

### Regenerate the control-flow PDF

Add or change milestones in the Mermaid block above, then regenerate
`process.pdf`; there is no separate PDF source. Use local Mermaid CLI
(`@mermaid-js/mermaid-cli` and `mermaid`, both 11.12.0) and Chromium,
installed outside the project. To use a system browser, set
`PUPPETEER_EXECUTABLE_PATH` to its executable. With `mmdc` on `PATH`, run
this in `arc/` using PowerShell. It neither starts the solver nor contacts
a model. View the long page at fit width and check the box contents and
arrows, not byte equality: Chromium's output can vary.

```powershell
$fence = '(?ms)^```mermaid[ \t]*\r?\n(.*?)^```[ \t]*\r?$'
$chart = [regex]::Matches((Get-Content -Raw -Encoding utf8 README.md), $fence)
if ($chart.Count -ne 1) { throw 'Expected one Mermaid chart in README.md.' }
$source = [IO.Path]::GetTempFileName()
try {
    [IO.File]::WriteAllText($source, $chart[0].Groups[1].Value)
    mmdc -i $source -o process.pdf --pdfFit --width 1240
    if ($LASTEXITCODE -ne 0) { throw 'Mermaid rendering failed.' }
} finally {
    Remove-Item -LiteralPath $source
}
```

## The workbench

Every tool takes JSON and answers with one JSON document. OpenCode shows the
tools to the agent as `arc_<tool>`.

| Tool         | Arguments                                                                                              | What it does                                                                                                                           |
| ------------ | ------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------- |
| `puzzle`     | none                                                                                                   | Original training pairs, current kept [synthesis pairs](#synthesis), and the test input with [components](#separation) when enabled    |
| `examples`   | `id?`, `view?` (`model` or `full`)                                                                     | Lists the solved examples and what becomes of their objects, or returns one: its world model, or all of it                             |
| `grammar`    | none                                                                                                   | The grammar of the Nucleoid code that the examples use                                                                                 |
| `components` | `scope` (`test`), `side?` (`input`), `connectivity?`, `same_color?`, `gap?`                            | Separates the test input into connected components and measures each                                                                   |
| `define`     | `class_declaration`, `declarations`, `output_canvas`                                                   | Sets the world model, checked by a Nucleoid run without objects                                                                        |
| `instances`  | `scope`, `pair?`, `instances[]` (`input_instance_matrix`, `output_instance_matrix?`, `implementation`) | Sets the objects of one training pair or of the test input                                                                             |
| `execute`    | `scope`, `pair?`                                                                                       | Runs the rules over the objects and returns their output states                                                                        |
| `synthesize` | `pair`, `variation?`, `implementations[]?`                                                             | Makes a variation of one training pair, a moved and turned copy of each object; with `implementations`, runs the rules over the copies |
| `render`     | `instance_name`, `output_instance_matrix`, `pair?`, `variation?`                                       | Takes the agent's drawing of one test object or of one synthesized copy, crops it and places it at the output state's `x` and `y`      |
| `submit`     | `override?`                                                                                            | Composes the prediction from the drawings and freezes it                                                                               |
| `status`     | none                                                                                                   | The work so far, what remains and every open check                                                                                     |

`examples` is offered only with the delivery `tool`, see
[Examples](#examples).

An accepted call answers `{"ok": true, …}`. Where it applies, the answer lists
`checks`, what does not agree with the puzzle yet, and `remaining`, the
operations that still have work. `remaining` is data, not an order: the agent
decides. A submission does not wait for an operation marked `optional`.

A refused call answers `{"ok": false, "error": …, "issues": [{"code", "path",
"expected"?, "actual"?}]}` and changes nothing. When Nucleoid is what failed,
the answer also carries its `diagnostic` and the `program` it ran, so the line
and column of the diagnostic can be read.

Either answer also says `"repeated": true` when the same call has come to the
same end before: it met the same refusal while the work stood as it does now,
or it was carried out and left the work exactly as it is now. A tool that
only reads, `puzzle`, `examples`, `grammar`, `components` or `status`, is
marked only when it is refused. A call that ends the same way three times in
a row [ends the agent's turn](#conductors).

### Separation

The workbench separates only the test input as it opens, before the agent is
asked anything. `puzzle` hands the components over with the test input.
Training inputs and outputs are still returned as grids, without component
hints. Shortened to one training pair and one test component:

```json
{
  "ok": true,
  "puzzle_id": "3aa6fb7a",
  "separation": { "connectivity": 8, "same_color": false, "gap": 0 },
  "train": [
    {
      "pair": 1,
      "input_matrix": ["…"],
      "output_matrix": ["…"]
    }
  ],
  "synthesized": [],
  "test": {
    "input_matrix": ["…"],
    "input_components": [
      {
        "component": 1,
        "x": 5,
        "y": 0,
        "width": 2,
        "height": 2,
        "volume": 3,
        "colors": [8],
        "crop": [
          [8, 8],
          [0, 8]
        ]
      }
    ]
  }
}
```

A component is a group of nonzero cells that touch. Its `x`, `y`, `width`,
`height` and `volume` are the measures that an object's statement gives, and
its `crop` is the object's `grid`: its cells, cropped to their bounding box.
The `crop` laid at `x` and `y` on a matrix of zeros is the object's
`input_instance_matrix`. The `components` tool returns those matrices whole
and lets the agent separate the test input with other options. It takes
`scope: "test"` and an optional `side: "input"`, but no `pair`. Requests for
training grids or outputs are refused with `invalid_arguments`.

The components are a first cut, not the objects. Step 7 of
`agent/agents/solver.md` tells the agent to start from them for the test input,
then join or split them as the objects in the training pairs suggest. In 125
of the 183 annotated pairs of the datasets, the objects are exactly these
components.

`workbench.separation` says how cells join at startup. `null` skips startup
separation, so `puzzle` answers without component hints. It does not
disable the `components` tool.

| Setting        | Default | Meaning                                                               |
| -------------- | ------- | --------------------------------------------------------------------- |
| `connectivity` | `8`     | `8` joins cells that share a side or a corner, `4` only a side        |
| `same_color`   | `false` | Whether joined cells must have the same color                         |
| `gap`          | `0`     | How many cells may lie between two cells that still join, `0` to `30` |

### Examples

The instruction datasets are the few-shot examples. Two settings decide what
the model sees of them:

- **`few_shot.scope`** picks the datasets: `all` of them, the genesis ones
  with the `puzzle`'s own, or `none`.
- **`few_shot.delivery`** is the way they reach the model:
  - `context`, the default, puts them all into its context before its first
    step. The workbench hands them over as its protocol's instructions, one
    JSON document, and OpenCode adds that to the system prompt of every
    request.
  - `tool` leaves the choice to the agent. The tool `examples` lists the
    datasets and returns the ones the agent asks for, as their world model
    alone or in full.

The document holds every dataset whole. Shortened to one:

```json
{
  "examples": [
    {
      "id": "dae9d2b5",
      "changes": { "moved": 7, "recolored": 14 },
      "example": {
        "class_declaration": "…",
        "declarations": ["…"],
        "output_canvas": "FIT",
        "dataset": ["…"]
      }
    }
  ]
}
```

**A model fine-tuned on the datasets** needs no examples. Set
`few_shot.scope` to `none` and name that model, which needs an entry in
[`agent/opencode.jsonc`](#the-agent).

The `changes` of an example count what becomes of its objects between the
input and the output, over all its pairs:

| Change               | The object                                  |
| -------------------- | ------------------------------------------- |
| `moved`              | keeps its outline in another place          |
| `turned`, `mirrored` | is its input figure turned or mirrored      |
| `recolored`          | keeps its outline in other colors           |
| `grown`, `shrunk`    | has more cells, or fewer                    |
| `reshaped`           | has as many cells in another shape          |
| `removed`, `added`   | is only in the input, or only in the output |
| `unchanged`          | is the same                                 |

The workbench computes them from the annotated matrices, so a new dataset
needs no description. Step 2 of `agent/agents/solver.md` tells the agent how
to use them: choose several related examples, not only the closest one, look
at their world models, go through the closest ones in full, and come back for
more whenever a rule, a refused call or an open check calls for it. It also
says which tool takes or returns each key of an example, since they have the
same names.

### Checks

A **hard check** refuses the call. An **open check** lets the call through and
stays listed until it is resolved.

| Check                                                                                                            | Code                                        | Kind |
| ---------------------------------------------------------------------------------------------------------------- | ------------------------------------------- | ---- |
| An instance matrix has its grid's size                                                                           | `shape_mismatch`                            | hard |
| Every nonzero cell of an input instance is the grid's cell                                                       | `cell_mismatch`                             | hard |
| An input instance has at least one cell                                                                          | `empty_instance`                            | hard |
| No input instance holds every cell of another one                                                                | `contained_instances`                       | hard |
| Each implementation constructs an object, under a name of its own                                                | `nucleoid_error`, `duplicate_instance_name` | hard |
| The `x`, `y`, `width`, `height`, `volume` and `grid` an implementation gives are what the object's cells measure | `state_mismatch`                            | hard |
| The rules give every object a state, and no other object                                                         | `no_object`, `unknown_object`               | hard |
| Every nonzero cell of an input belongs to an object                                                              | `uncovered_cells`                           | open |
| A training pair's output objects compose to the pair's output                                                    | `output_mismatch`                           | open |
| A training object's output state is what its output cells measure                                                | `state_mismatch`                            | open |
| A test object's drawing is what its output state describes                                                       | `drawing_mismatch`                          | open |

A `grid` is compared when the class has it and it is a list. It must be the
object's cells, cropped to their bounding box. Only the input states are held
to it, since the rules leave `grid` as the object came.

When an object does not fit its statement, the fault may be in its matrix. If
other objects hold some of the same cells, a `shared_cells` issue comes first
and names those cells and objects. Shared cells alone refuse nothing: two
lines of one color may cross.

An object that holds every cell of another one is refused, and the issue
lists the objects it holds by index. Such an object is usually the whole
grid, or a figure that is set once whole and once in its parts. Two objects
with the same cells hold each other.

An object whose output state has `volume` `0` is not drawn: it needs no
drawing, and only its volume is compared.

`workbench.gate` says what open checks mean for `submit`:

| Gate       | A submission with open checks                                 |
| ---------- | ------------------------------------------------------------- |
| `strict`   | is refused                                                    |
| `override` | is refused unless the agent passes `override: true` (default) |
| `off`      | passes                                                        |

A submission is always refused while a step is missing: objects that are not
set, rules that have not run under the current world model, or a test object
without its drawing. Synthesis is never such a step.

### Synthesis

Synthesis makes more pairs from the training pairs, so that the agent can
try its rules on objects the puzzle does not show. It is a tool the agent
uses between learning and predicting:

1. **Copies.** `synthesize` with a `pair` makes a variation of that training
   pair: a copy of each of its objects, moved and then turned as a routine
   says. The copies share one canvas, which starts as large as the pair's
   input and grows to hold them all. The answer lists each copy with its
   name, `<object>s<variation>`, its place and size, and its cells.
2. **Statements.** `synthesize` with `implementations` takes one statement
   for each copy, in any order: the name a statement gives its object says
   which copy it constructs. The rules run over the copies, and the answer
   returns each copy's output state.
3. **Drawings.** `render` takes the drawing of a copy as it takes that of a
   test object. A copy whose output state has `volume` `0` needs none.
4. **The synthesized pair.** Once no copy waits for a drawing, the copies
   whose drawings agree with their output states make up a pair: their
   inputs merged, and their outputs merged and framed by the output canvas.
   The terminal shows it, and the log keeps it under `synthesized`.

Before setting test objects, the agent rereads `puzzle`. Its `train` still
holds only the original pairs, in puzzle order. Beside it, `synthesized`
lists the kept pairs as of that read, each with its source `pair`,
`variation`, `input_matrix` and `output_matrix`. A variation contributes
only once settled under the current model and only if at least one copy
validated. In a mixed result, only the validated copies make up the grids.
Pending, wholly rejected and stale variations contribute nothing; if none
are kept, the list is empty. The agent refreshes this reference after
changes to the model, training objects or synthesis. These pairs do not
enter training replay, test execution or composition.

| Check                                                                                                    | Code                                                              | What follows                                 |
| -------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- | -------------------------------------------- |
| Each copy has one statement, under the copy's name                                                       | `unknown_instance`, `duplicate_instance_name`, `missing_instance` | The call is refused                          |
| The `x`, `y`, `width`, `height`, `volume` and `grid` a statement gives are what the copy's cells measure | `state_mismatch`                                                  | The call is refused                          |
| Nucleoid takes the statements and the rules, and the rules give every copy a state                       | `nucleoid_error`, `no_object`, `unknown_object`                   | The call is refused                          |
| A copy's drawing is what its output state describes                                                      | `drawing_mismatch`                                                | The copy is left out of its synthesized pair |

Synthesis stands beside the puzzle: it opens no check, and `remaining` marks
its steps `optional`. A copy has no expected output, so what a variation
shows is whether the rules run over objects in other places and
orientations, what they make of them, and whether the agent's drawings fit
the states.

A new world model makes a variation's states stale until its statements are
handed in again. New objects for a training pair forget that pair's
variations. A name that several objects share needs `pair`, and where
needed `variation`, to say which copy `render` draws.

`workbench.synthesis.routines` lists the routines; a variation's number
counts them from 1. The default is one routine: one cell right, one cell
down, a quarter turn clockwise.

```json
{
  "workbench": {
    "synthesis": { "routines": [{ "x": 1, "y": 1, "rotation": 90 }] }
  }
}
```

A run without `synthesize` in `workbench.tools` offers none of this.

### What stays with the program

The agent manages the flow. It does not get to decide the following.

- **The expected output.** It never enters the workbench. `flow.ts` reads it
  after the prediction is frozen.
- **The answer grid.** No tool takes one. The prediction is composed from the
  drawings, each placed where the rules put its object.
- **The state.** Only an accepted call changes it, a refused call changes
  nothing, and nothing changes after `submit`.
- **The score.** The agent is told that the prediction is frozen, never
  whether it is right.

## Layout

```
arc.ts                     Entry point: arguments, exit status, failure box
arc.config.json            The default configuration, every setting spelled out
agent/
  opencode.jsonc           OpenCode: the model, the tool server, the tool policy
  agents/solver.md         The agent: its instructions and its permissions
src/
  app.ts                   Composition root: builds a run from a configuration
  flow.ts                  One run: workbench, conductor, milestones, score
  builtins.ts              Imports every built-in implementation
  conductor/               Who manages the flow
    conductor.ts             The contract, the agent events, the registry
    opencode.ts              Runs an OpenCode agent, turn by turn
    opencode-host.ts         Starts the thread that hosts OpenCode, and talks to it
    opencode-worker.ts       That thread: one OpenCode, one session at a time
    opencode-events.ts       Reads OpenCode's events, counts repeated calls
    attach.ts                Waits for an agent that is started elsewhere
  workbench/               What the agent works with
    workbench.ts             Dispatches calls, keeps the trace, answers refusals
    progress.ts              The components, the world model and the objects so far
    findings.ts              The checks
    tool.ts                  The `@tool` decorator, `Rejection`
    toolset.ts               The base of a tool set, `open` and `defined`
    nucleoid.ts              Runs the rules for the tools; a Nucleoid failure becomes a refusal
    tools/study.ts           puzzle, examples, grammar, components, status
    tools/modeling.ts        define, instances, execute
    tools/synthesis.ts       synthesize
    tools/composition.ts     render, submit
    schema.ts                The arguments of each tool
    few-shot.ts              The examples as one JSON document
    server.ts                The tools over HTTP, as a Model Context Protocol server
    events.ts, settings.ts   What a call shows; the tool names and gates
  catalog/                 Writes `dataset.pdf`, with a PDF writer of its own
  nucleoid/                Runs Nucleoid programs; composes them from a world model
  domain/                  Grids, the world model, object states, changes, variations, schemas
  data/                    Puzzles, instruction datasets, the grammar
  config/                  The configuration schema, loader and environment files
  core/                    Registry, decorators, validation, errors
  reporting/               Milestones, the terminal reporter, the run log
  dataset/                 The instruction datasets, one JSON file each
arc.ebnf                   The grammar of the code in the instruction datasets
process.pdf                The Mermaid diagram in this README; generated
dataset.pdf                Every instruction dataset, for reading; generated
data/                      The ARC puzzles
docs/                      One progress record for each puzzle worked on
run-puzzles.ps1            Solves several puzzles at once
```

## Configuration

`arc.config.json` holds every setting with its default. A setting left out
takes its default, an unknown key is an error, and `bun start --print-config`
prints what a run would use. Paths start from this directory.

| Setting                        | Default      | Meaning                                                            |
| ------------------------------ | ------------ | ------------------------------------------------------------------ |
| `puzzle_id`                    | `9af7a82c`   | The puzzle a run without an ID solves                              |
| `paths`                        | see the file | Puzzles, datasets, grammar, dataset PDF, logs, environment files   |
| `few_shot.scope`               | `all`        | `all`, `none`, or `puzzle`: the genesis ones and the puzzle's own  |
| `few_shot.delivery`            | `context`    | `context`: all from the start; `tool`: the ones the agent asks for |
| `reporter`                     | `terminal`   | What shows the run                                                 |
| `nucleoid`                     | `process`    | What runs Nucleoid: `executable`, `timeout` (seconds)              |
| `conductor`                    | `opencode`   | Who manages the flow                                               |
| `workbench.tools`              | all eleven   | The tools the agent is offered; `submit` must be among them        |
| `workbench.gate`               | `override`   | What open checks mean for a submission                             |
| `workbench.separation`         | touching     | Startup [separation](#separation) of the test input; `null` skips  |
| `workbench.synthesis.routines` | one routine  | How each variation moves and turns the objects of a training pair  |

`reporter`, `nucleoid` and `conductor` each select a registered
implementation, by name alone or as `{"use": name, "options": {…}}`.

### Conductors

**`opencode`** runs the agent with OpenCode's SDK, one message a turn.
`package.json` names the exact version of the SDK, because another one may
tell the model something else.

The turns share one session, the conversation that the model sees, unless the
agent repeats itself. A model that finds its own calls in the conversation can
go on making them: a refused call, or a round of accepted calls that leaves
the same checks open each time. So the turn ends when the same call ends the
same way for the third time in a row: refused as before, or carried out
without a change to the work. The next turn starts a new session. A call's
count starts over when it ends another way or the work has changed. A call
that only reads counts only when it is refused. In the new session the model
sees its instructions, the examples and the message with its work so far, and
nothing of what it repeated. The terminal says when this happens, and the log
lists the `sessions` of the run.

| Option        | Default                         | Meaning                                                                           |
| ------------- | ------------------------------- | --------------------------------------------------------------------------------- |
| `agent`       | `solver`                        | The agent file, `<config>/agents/<agent>.md`                                      |
| `model`       | `openrouter/qwen/qwen4-35b-a3b` | The model, as OpenCode names it                                                   |
| `config`      | `agent`                         | The directory OpenCode reads its configuration and agents from                    |
| `home`        | `.opencode-home`                | Where OpenCode keeps the sessions and data of these runs                          |
| `workspace`   | `null`                          | Where each run gets its working directory; `null` picks a shared system directory |
| `turns`       | `3`                             | How many messages the agent may get                                               |
| `repeats`     | `3`                             | How often in a row the same call ends the same way before the turn ends           |
| `timeout`     | `3600`                          | Seconds the agent may take over all its turns                                     |
| `environment` | `["OPENROUTER_API_KEY"]`        | The variables OpenCode inherits besides the system's own                          |

**`attach`** starts no agent. It prints where the workbench listens and the
`Authorization` header a request must carry, and waits until some agent has
submitted. Any client of the Model Context Protocol can attach: Streamable
HTTP, JSON answers, no session. Its options are `agent` and `model`, the
names the header and the log show, and `timeout`. The run cannot end the turn
of such an agent: when it repeats a call, it only reads `"repeated": true`.

Whether the examples reach the agent's model is up to its client, which may
cut or leave out a server's instructions. With the delivery `tool`, the agent
asks for them instead:

```json
{
  "conductor": { "use": "attach", "options": { "timeout": 600 } },
  "few_shot": { "delivery": "tool" }
}
```

### The agent

`agent/` is all OpenCode reads. It runs in a thread of this process, and yet
apart from everything else on the machine:

- **Its own configuration.** Only `agent/` applies. Project and global
  OpenCode configuration, and Claude Code's files, are switched off.
- **Its own home.** Sessions, data, cache and state go to `.opencode-home/`,
  so a run sees no login or session of an OpenCode of your own. The key comes
  from the environment.
- **An empty working directory**, made for the run under a path that names
  nothing private and removed afterwards. OpenCode tells the model this path.
- **A short environment.** The thread sees the system's variables, the proxy
  ones, and those named in `environment`. Nothing else of this process's
  environment reaches it.
- **Only the workbench's tools.** The agent's permissions and the
  configuration's policy both deny everything but `arc_*`: no files, no
  shell, no web. A call that a changed agent file leaves to a person is
  refused, since nobody is there to ask.
- **The tools first.** The model is asked nothing before OpenCode has the
  workbench's tools. Without them after 30 seconds, the run fails.
- **Nothing left behind.** OpenCode opens no port, and its thread ends with
  the run.

`agent/opencode.jsonc` declares the default model and pins its request
fields: temperature `0`, `top_p` `1`, `top_k` `1`, seed `42`, no reasoning,
and the one provider `venice/fp8` without fallbacks. Another model needs an
entry there, then `--model`. The prices in the entry only feed the
cost that the summary shows.

`agent/agents/solver.md` holds the agent's instructions and `steps`, the
number of model requests one message may take.

### What the model reads

The [ARC instructions](../.claude/rules/arc.instructions.md) ask for JSON in
every message, with the exceptions an agent cannot work without. These are all
of them:

- **Prose that the solver writes:** the instructions in
  `agent/agents/solver.md`, and the descriptions of the tools and their
  arguments.
- **Prose that OpenCode writes:** the model's name, the date, the working
  directory, and its own answers when a call never reaches the workbench:
  an unknown tool, arguments that do not match a tool's schema, or the step
  limit.
- **JSON, for everything else:** the examples, the task message, the message
  that tells the agent to go on, and every answer of the workbench, with error
  codes and field paths instead of explanations. Nucleoid's own diagnostics
  have a JSON field of their own.

The few-shot examples are all instruction datasets, the running puzzle's
own included. The `puzzle` answer's `synthesized` pairs are produced during
the run and do not change that library.

## Decorators

| Decorator                  | Where                           | What it does                                                  |
| -------------------------- | ------------------------------- | ------------------------------------------------------------- |
| `@tool(definition)`        | every tool method               | Offers the method to the agent and checks its arguments       |
| `@requires(check)`         | every tool but `status`         | States a precondition: `open`, `defined`                      |
| `@serialized`              | `Workbench.call`                | Runs the calls an agent sends at once one at a time, in order |
| `@recover(handler)`        | `Workbench.dispatch`            | Turns a refused call into the answer the agent reads          |
| `@retry(policy)`           | the OpenCode conversation       | Gives the agent another turn while it has not submitted       |
| `@timed(report)`           | `Flow.solve`                    | Measures the run for the summary                              |
| `@memoize`                 | the examples, the grammar       | Reads a file once                                             |
| `@registry.register(name)` | conductors, runtimes, reporters | Makes a class selectable by name in the configuration         |

They are standard (TC39) decorators, which `tsx`, `tsc` and Bun all run.

## Extend

**A tool.** Add a method to a tool set, or a tool set to `Workbench`:

```ts
@tool({ name: "palette", description: "…", input: PaletteInput })
@requires(open)
palette({ scope, pair }: PaletteInput): Promise<Answer> { … }
```

Then add its name to `TOOL_NAMES` in `workbench/settings.ts`, a `Display` kind
in `workbench/events.ts`, and the milestone that shows it. `@tool` goes above
a method's other decorators. A tool that changes nothing says `reads: true`
in its definition, so that carrying it out again is not counted as a repeat.

**A conductor.** Implement `Conductor`, register it, and import the module in
`builtins.ts`:

```ts
@conductors.register("my-agent", Options)
export class MyAgent implements Conductor { … }
```

A conductor displays nothing. It reports `AgentEvent`s, and `flow.ts` calls
the milestones.

## Limits

- **The canvas.** The output is composed on a canvas that starts as large as
  the input and grows where an object reaches past it; `FIT` crops it to
  what is drawn. A blank row or column at the edge of an expected output is
  out of reach either way. With their own annotations, the datasets of
  `8be77c9e` and `fafffa47` therefore do not compose to an exact match.
- **Lenient Nucleoid.** A rule that misspells a property often runs without
  an error and yields a wrong state. The checks catch what the training
  pairs can show, not more.
- **Cost.** An agent takes many model requests for one puzzle, each with the
  conversation so far and with the examples in its context. On 19 December
  2026 those were 34 datasets in 267,545 characters, and a first request with
  them took 134,747 tokens of the default model, against about 4,600 without.
- **Loops.** The default model answers at temperature 0 and can go round in
  circles. On 19 December 2026 a run on `3aa6fb7a` made the same two refused
  calls 132 times each, which took $0.78 of its $0.86 and ended only when
  OpenCode shortened the conversation. On 20 December a run on the same puzzle
  defined the same world model, set the same object and ran the rules 15
  times, each time with the same open check, until the step limit ended the
  turn. That is why a call that is refused the same way, or carried out
  without a change, for the third time in a row
  [ends the turn](#conductors). Whether the model does better in a new
  session is not measured yet. Calls that differ a little each time, and calls
  that only read, go on until the limits on steps, turns and time.
- **Components.** The separation joins cells that touch, whatever their
  colors. Figures that touch come as one component, and a figure in several
  parts comes as several: in 58 of the 183 annotated pairs of the datasets,
  the objects are not the components. The agent is told to join and split
  test components as needed. Whether a model does so is not measured: the
  one real run with components, on `3aa6fb7a`, needed neither and also had
  training components. Before separation was restricted to the test input,
  components made the `puzzle` answer larger by 1,490 characters for the
  median training puzzle and by 16,046 for the largest.
- **Room.** The default model has 500,000 tokens of context, which about a
  hundred datasets of that size would fill. From then on, the examples need
  the delivery `tool`, a narrower scope or a model fine-tuned on them.

## Verification

The repository keeps no automated tests for the ARC project. The solver is
checked with `bun run typecheck`, `bun run lint`, and offline runs that call
no model:

- **The workbench.** The annotations of all 30 puzzle datasets were played
  through the tools, as an agent with their answers would. Every call was
  accepted, and 28 predictions matched exactly; the other two are the canvas
  limit above.
- **Synthesis.** The copies and the synthesized pairs equal those that the
  fixed pipeline's own functions made, on every annotated pair of the
  datasets and every pair of its run logs: 1,508 variations under seven
  routines, and 40 pairs. From nine of those logs, the statements and drawings
  recorded for synthesized instances were played through the tools: all 48
  output states equal the recorded ones, and all 48 drawings were validated.
  One recorded variation was refused, because a statement in it gives the place
  of the object it was copied from. With statements rewritten mechanically from
  the annotated ones, the rules ran over the copies of 114 of the 120 training
  pairs; the datasets' own validation rules refused the other six rewrites.
  On an offline `3aa6fb7a` replay, `puzzle` returned a mixed and a fully
  validated variation beside both originals, omitted both after a model
  revision, and returned only the one revalidated before setting test
  objects. The replay matched exactly in 40 calls, and in 13 with synthesis
  disabled.
- **The shape check.** The statements of all 310 objects of the 34 datasets
  passed it, and so did matching statements of a copy of each, moved and
  turned. A statement with another shape in the same box was refused for each
  of the 310, and for its `grid` alone.
- **Separation.** Before separation was restricted to the test input, the
  5,505 components that `puzzle` returned for all 400 training puzzles,
  1,702 inputs, matched an independent flood fill, and their crops laid at
  their places rebuilt every input. In 16 of the 30 puzzle datasets the
  annotated objects are the components in every pair. With each object's
  matrix built from its component alone, every call for those 16 was accepted
  and all 16 predictions matched exactly, and what their 92 annotated
  statements say of place, size, volume and `grid` is what the component gives.
  With test-only separation, the offline `3aa6fb7a` replay still matched exactly,
  replaying both training pairs and validating both copies in one variation.
- **Objects that hold others.** No annotated pair of the 34 datasets has one,
  and the objects of all 183 pairs were accepted. With the first object of a
  pair given the cells of the second one as well, the call was refused, and
  the issue named that object, in each of the 72 pairs with two objects or
  more.
- **Examples.** The `changes` of all 34 datasets, 310 objects, equal those of
  a second computation that shares no code with the first. In runs against the
  scripted model described next, the system prompt of every request held each
  dataset in scope exactly once, equal to its file, and no path of this
  machine but the run's own.
- **OpenCode.** Runs went end to end through the SDK, version 2.4.5,
  against a scripted stand-in for the model, with every outbound connection
  refused and recorded. They covered two puzzles solved exactly, refused
  calls, the synthesis of every training pair, a run without the
  `synthesize` tool, a second turn, an agent that never submits, the step
  limit, tools outside the workbench, a call left to a person, an unknown
  agent, an unknown model, a rejected key, a failing model, the time limit,
  and a workbench that is slow, cannot be reached or refuses the token.
  Nothing reached outside the machine, and no process or directory was left
  behind. Six runs at once shared one OpenCode home and were all exact.
- **Repeated calls.** Against the same stand-in, the calls of the run in
  [Limits](#limits) ended their turn after eight model requests, and the calls
  with which that run solved the puzzle then solved it in a new session. Loops
  on an unknown tool, on malformed arguments and on arguments of the wrong type
  ended too, as did one with accepted calls in between and one of four equal
  calls in a single request. No request followed the last refusal. A
  submission refused nine times while the work went on ended nothing, and
  neither did a run whose only refusals came from the step limit. The 75 calls
  of the run of 20 December in [Limits](#limits), made one by one, ended their
  turn after the nineteenth, when one `define` had ended the same way three
  times in a row, and the puzzle was then solved in a new session. Two of the
  calls before it set an object that holds another and were refused. A round
  of accepted calls that every session repeated ended all three turns and the
  run. A loop of `status` calls ended only at the step limit.
- **The dataset PDF.** `dataset:pdf` writes the same bytes as the generator of
  the fixed pipeline did for the same datasets and text.
- **`attach`.** A protocol client listed the tools, solved a puzzle, and was
  refused without the token, with a browser's `Origin` header, on another
  path and with `GET`.

Only a few runs with a real model have been made, four of them on `3aa6fb7a`
with the delivery `context`, and none used `synthesize`. Three came before the
components: exact in 289 calls for $0.86, wrong in 4 cells in 18 calls for
$0.04, and, with the shape check and the limit on repeated refusals, exact in
75 calls for $0.22. The fourth, on 20 December 2026, had the components with
the puzzle: exact in 13 calls and 64 seconds for $0.03. Every object it set
was a component it had been given, and its one refused call held two matrices
that each lacked a cell of their component. No object held another and no
call was repeated, so the two newer checks had nothing to do. Four runs show
no trend: the first two had the same code and settings. How well an agent
solves puzzles this way is not measured.

## Instruction datasets

The instruction datasets in `src/dataset` are the few-shot
[examples](#examples) of every run: the model has them all in its context from
the start, or the agent asks for them one by one. An example has every
property of its file and its full-canvas matrices. `DatasetDirectory` in
`src/data/library.ts` reads every `dataset.<id>.json` file directly in that
directory, sorted by filename, once per run, and checks it against
`InstructionDatasetSchema` in `src/domain/schema.ts`. A file that does not
match stops the run: before the agent starts, or, with the delivery `tool`,
when it first asks for an example. New datasets need no import or
registration.

By default, a run takes all instruction datasets, including the shared
genesis examples, whichever puzzle it solves. The
[`--only-puzzle-dataset`](#run) flag, or `few_shot.scope` set to `puzzle`,
narrows them to the genesis datasets and the running puzzle's own
`dataset.<puzzle_id>.json`. Puzzle datasets are recognized by their
eight-digit hexadecimal ARC IDs and matched case-insensitively; every other
file counts as a genesis dataset.

Each non-genesis puzzle has exactly one `dataset.<puzzle_id>.json`, containing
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
case is a block whose shape none of its pairs shows, and its own `unknown`
case gives that block's point color 0 and no cell, as its paragraph below
describes. The rules of `dataset.0ca9ddb6.json`, `dataset.c8f0f002.json`, and
`dataset.0d3d703e.json` compare an object's own color with the colors of
their training pairs, so an object whose color is not one of those colors is
unknown: each of their use cases holds an object of a training shape in a
color that none of the dataset's pairs shows. Each of the three ends its rules
with `if $Object.kind is unknown:` and the body `$Object.volume is 0`, so that
object keeps its position, box, and color but no cell, as
`dataset.25d8a9c8.json` empties a cleared row, and its output mask and the use
case's output are empty. The rules of every other puzzle dataset compare no
object's color with a training color, and none of them has a use case.
A puzzle's own dataset is among the examples of that puzzle's runs, so the
agent of a puzzle that has a dataset can read its expected test output there.
That is intended: the datasets are being prepared as few-shot examples, and
these runs are not yet held-out tests.

The genesis datasets are `dataset.core.json`, `dataset.extension.json`,
`dataset.curve.json`, and `dataset.line.json`. They are the shared examples of
the genesis puzzle `3aa6fb7a`, the training puzzle the first solver was built
and [benchmarked](#benchmark) on, and every run with examples has them, with
or without `--only-puzzle-dataset`. The puzzle's own pairs are in
`dataset.3aa6fb7a.json`, like those of every other puzzle. Their pairs are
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
Each genesis class takes `grid` first and the optional `kind` second, then the
standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`, then
its descriptive properties in their existing order, and every implementation
passes its object's input cells first, as `grid`, then its kind, as a bare word, `kind=l6747` for a corner, `kind=l7544` for a point,
`kind=l8001` for a line, or `kind=unknown` for the object of a use case, and
then the input shape's bounding-box `width` and
`height` and its input mask's `volume`, its number of nonzero cells. The class
default `kind: str = 'default'` names no geometry and applies to no pair.
Every rule transforms only the objects of one kind: each `if` opens
with `$Object.kind is` and that kind, joined to its other conditions with `and`, as
in `if $Object.kind is l7544 and $Object.vertex_color is 4:`, and the line's volume
rule sits under `if $Object.kind is l8001:`. No rule assigns `kind`, so every
object keeps its input kind in its output, and each guard reads the live kind,
which never changes. No
rule reads other objects, and an object of any other kind, such as the
default `default` or an invented one, matches no rule and keeps its input
state, so it needs no rule of its own. A rule
that grows a shape computes its new size
from its first values in its kind's branch: a core corner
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
`if $Object.kind is l8001:`. Every
native output snapshot therefore carries its shape's output bounding box and
number of nonzero cells, so `output_value.x` and `output_value.y` equal
`output_x` and `output_y`. A line points toward its color-8 endpoint: its
orientation is 270, 90, 0, or 180 when the endpoint is on the left, on the
right, at the top, or at the bottom, and it keeps that orientation as it grows
away from the endpoint. A curve point, a single cell, is at orientation 0, and
its rim makes a V that points toward the point, its vertex: the color-4 rule
sets `$Object.orientation is 180`, because its color-8 arms go up and the V points
down, while a color-9 point keeps 0, because its color-2 arms go down and the
V points up. The genesis rules match kinds, categorical colors, and
orientations with `is`, the spelling of `==` that
[NUC 86](../docs/nuc-0086.md) adds, as in the line header
`if $Object.kind is l8001 and $Object.orientation is 270:`, and the line rules
assign bare words with `is`, as in `$Object.extension_direction is right`.

Each genesis dataset opens its declarations with a validation rule too, as
every puzzle dataset does. `dataset.core.json` and `dataset.extension.json`
hold every corner to its own colors with
`if any cell in $Object.grid.flat(): cell not in [0, $Object.vertex_color, $Object.vertical_segment_color, $Object.horizontal_segment_color]:`,
whose body throws
`'Object grid {{$Object.grid}} contains a color other than its vertex and segment colors'`;
the corner rules read those three colors, so they must be the grid's.
`dataset.curve.json` holds every point to a single cell of its vertex color
with `if $Object.grid is not [[$Object.vertex_color]]:`, whose body throws
`'Object grid {{$Object.grid}} is not one cell of color {{$Object.vertex_color}}'`,
because its rim assumes a 1 by 1 point. `dataset.line.json` holds every line to
one cell of thickness with
`if min of [$Object.width@first, $Object.height@first] is not 1:`, whose body
throws `'Object grid {{$Object.grid}} is not one cell thick'`, because its
rules extend a line along its length; it reads the input size with `@first`,
because those rules grow it. No rule changes the colors, so the other three
read them live. Every object of the four datasets, the use cases' included,
passes its rule, so the rules throw for none of them, and every snapshot is
unchanged.

Instance `implementation` snippets use named constructor arguments whose names
match the parameters in their class declarations. The canvas size is not one
of them: every program the solver runs starts with the declarations
`canvas_width = <columns>` and `canvas_height = <rows>`, the size of the pair's
`input_matrix` or of the test input (`src/nucleoid/world.ts`), so rules read it
from those variables. They are variables, not object properties, so the input
and output states and `Object[:]` do not include them. Native snapshots are
captured the same way, with the pair's `input_matrix` size declared first.

Every class takes `grid` first, the object's input cells: its input mask
cropped to its nonzero bounding box, as `crop` in `src/domain/matrix.ts` crops
it, as a list of rows that holds each of the object's cells in its color and
`0` wherever the box holds no cell of the object. Its constructor stores it
first, with `this.grid is grid`, and every implementation passes it first as a
list literal, such as `grid=[[3, 3, 8], [3, 7, 0], [5, 0, 0]]` for the first
training input of `dataset.6150a2bd.json`, `grid=[[1, 1, 1]]` for the one-row
bar of `dataset.25ff71a9.json`, or `grid=[[2]]` for a single point. In every
instance of every dataset, the grid has the input state's `height` rows and
`width` columns, starts at its `x` and `y`, and holds its `volume` nonzero
cells. No rule assigns `grid`, so every output state keeps its object's input
grid while the rules set its `x`, `y`, `width`, `height`, and `volume`: an
object's output cells are in its output mask, not in its `grid`. Every
dataset's validation rule names it in its error message, and most of them read
it, as the paragraph on validation rules below describes. No descriptive
property is a matrix of cells. Every class has taken `grid` since 29-Nov-2026,
at the user's request.

Every class takes `kind` second, right after `grid`, as an optional parameter
whose default, `kind: str = 'default'`, names no geometry, and its constructor
stores it second, with `this.kind is kind`. Every implementation passes its
object's kind right after its grid, such as `kind=l9100`, `kind=l4262` for a block shape of
`dataset.27a28665.json`, or `kind=unknown` for the object of a use case, so
no pair's object takes the default. In every dataset but
`dataset.27a28665.json`, whose size rules shrink every block to its output
point, each rule transforms only the kinds it is written for: it sits in an
`if` that opens with the kind, as in `if $Object.kind is l9100:`, joined to the
rule's own conditions with `and`. No rule assigns `kind`, and an `if` body never
holds a `$Object.kind is ...` statement, so every object keeps its input kind in
its output, and each guard reads the live kind, which never changes. Rules that share a guard sit
in one `if` block,
because a class-level `if` replaces an earlier one with the same condition
text, and the statements of a block run in order. An object of any other
kind, such as `default` or an invented one, matches no rule and keeps its
input state, while every dataset with a use case also has a case for the kind
`unknown`, which leaves such an object no cell. The parameter comes after `grid` and before the standard entries and the
descriptive parameters, in the order of the constructor's assignments: Nucleoid
lets a default occupy any parameter slot, here between the required `grid` and
`x`, and every implementation names its arguments. A kind acts as a child class that the
implementation assigns once and the rules only read. The property was called
`tag` until 24-Nov-2026.

Every dataset opens its `declarations` with one validation rule: a class-level
`if` whose condition states, as a fact about one object's input, the way an
object breaks the assumption that the dataset's rules make, and whose body
throws a message that names the object's grid, as in
`if any cell in $Object.grid.flat(): cell not in [0, $Object.color]:` with the
body
`throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color}}'`.
The conditions are declarative: they describe the offending object rather than
compute a count through a chain of calls, with the quantifiers
`any NAME in COLLECTION: CONDITION` of [NUC 62](../docs/nuc-0062.md), nested
where two cells are compared, the counting quantifier
`exactly COUNT NAME in COLLECTION: CONDITION` of [NUC 176](../docs/nuc-0176.md)
under `not`, the membership test `not in` of [NUC 97](../docs/nuc-0097.md),
`is not` between two lists, which compares their contents, a list comprehension
of [NUC 92](../docs/nuc-0092.md), and comparisons of the standard entries with
each other and with the canvas. A validation rule holds every object, whatever
its kind, so it opens with no kind guard, and it reads only input values:
`grid`, which no rule assigns, a property that no rule of its dataset changes,
or the `@first` value of one that a rule changes, such as `$Object.color@first`
where a rule recolors the object, because a live property that a later rule
changes would test the output value and throw for a valid object. An object
that breaks the rule stops the program: Nucleoid rolls back the instance, and
the workbench refuses the call with the message, whose double braces write the
grid as JSON, through the mustache interpolation of
[NUC 187](../docs/nuc-0187.md).
Every object of every dataset passes its validation rule, so the rules throw
for none of them, and every snapshot is unchanged. Each rule also holds for the
copies that [synthesis](#synthesis) makes, each object moved one cell right and
down and turned a quarter turn, as long as a copy is encoded consistently: the
agent may run its rules on such copies, and a rule that a copy breaks refuses
that call. Each dataset's own
paragraph below names its rule. Every dataset has had one since 2-Dec-2026, at
the user's request; the first, the one-color check of `dataset.9af7a82c.json`,
dates from 29-Nov-2026 and was rewritten on 2-Dec-2026 in the same declarative
style.

Every dataset writes its assignments with `is`, the opt-in assignment of
[NUC 93](../docs/nuc-0093.md), and its equality tests with `is` and `is not`,
the comparisons of [NUC 86](../docs/nuc-0086.md). Constructors set
`this.x is x`, class-level rules set `$Object.height is $Object.height@first * 2`,
and implementations construct
`o0c2414cf33eb is Object(grid=[[3, 3, 8], [3, 7, 0], [5, 0, 0]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=6)`;
each `target is value` builds exactly the syntax tree of `target = value`. When
a whole value, or the whole right operand of an `is` comparison, is one bare
word, it reads the name of that spelling if one exists and otherwise its own
text, so kinds and directions drop their quotes there, as in
`if $Object.kind is l6747:` and `$Object.extension_direction is right`, while
`this.kind is kind` reads the constructor's `kind` parameter. No dataset
program defines a name with those spellings, and the solver adds only
`canvas_width` and `canvas_height`. Inside the value of an `is` assignment,
the item words of [NUC 95](../docs/nuc-0095.md) read the same way, so every
implementation passes its kind as a bare word, as in `kind=l1707` or
`kind=unknown`, which the kind guards compare as whole right operands, as in
`if $Object.kind is l1707:`. Only the default of the `kind` parameter keeps its
quotes, `kind: str = 'default'`: accepted Nucleoid takes only a literal as a
parameter default and rejects the bare `kind: str = default` with
`SyntaxError: Expected a scalar literal parameter default`. The other
exception is the error message that each dataset's validation rule throws,
whose text holds spaces and double braces that no bare word can spell.
`src/nucleoid/process.ts` passes no syntax flag: the runtime reads `is`
assignments without one since `d945213`, which removed the opt-in syntax
options, so the solver needs that runtime or later. An older runtime reads
`o0c2414cf33eb is Object(grid=[[3, 3, 8], [3, 7, 0], [5, 0, 0]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=6)` as
three juxtaposed statements and raises `ReferenceError`. The solver's own
`canvas_width = 3` and `canvas_height = 3` lines keep `=`, which reads the
same. Every snapshot is the state that the same rules give when spelled with
`=`.

The code fields carry no `#` comments. The datasets have had none since
24-Nov-2026, at the user's request, and [`arc.ebnf`](arc.ebnf) derives none.

Every `input_instance_matrix` has exactly its pair's `input_matrix` row and
column counts, and every `output_instance_matrix` has exactly its pair's
`output_matrix` row and column counts, even when the two canvases differ.
Both masks are rectangular, with the object's cells at their canvas coordinates
and every other cell padded with `0`. The x/y metadata records the nonzero
bounding-box origin within the full mask, not an offset to apply again. This
storage framing is separate from `output_canvas`'s final composition/cropping mode.

Each dataset also sets `output_canvas`, how its output matrices are framed.
`EXACT` outputs keep the input matrix's dimensions, while `FIT` outputs are
cropped to the nonzero bounding box of their content. `dataset.27a28665.json`,
`dataset.28bf18c6.json`, `dataset.44f52bb0.json`, `dataset.9af7a82c.json`, and
`dataset.d631b094.json` are `FIT`; the other datasets are `EXACT`.

[`dataset.pdf`](dataset.pdf) shows every instruction dataset for reading.
Its contents page lists each dataset's `output_canvas`, pair and instance
counts, and page, with links and bookmarks. Each dataset follows in filename
order, on its own pages, with its `class_declaration`, `declarations`, and
`output_canvas`, then one box per pair: its `input_matrix` and
`output_matrix` drawn as grids in the terminal's colors, and one row per
instance with its `input_instance_matrix` and `output_instance_matrix` and its
`implementation`. Small grids put the instance rows beside the pair's grids;
larger ones stack them below. `bun run dataset:pdf` regenerates it from the
dataset files alone, through `src/catalog` and its dependency-free PDF writer,
without model calls. It reads the datasets as a run does, and stops with an
error on one that is not valid JSON or lacks a field that a run or the PDF
needs. Equal datasets give equal bytes, so an unchanged PDF
shows no diff. `/arc-dataset` regenerates it whenever it writes or changes a
dataset; never edit it by hand.

### Orientation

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
Matrices already follow the canvas axes: composition does not turn them.

### States

Every instance has `input_value`, its state before the rules, and
`output_value`, its state after them. The input snapshot is captured with the
class declaration alone; the complete declaration set immediately applies the
rules to new instances. A property that rules create, such as
`extension_direction` in `dataset.line.json` or `rim_color` in
`dataset.curve.json`, is absent from the input snapshot rather than filled
with an artificial default.

The input snapshot's `grid` holds the input bounding box's cells, its `x` and
`y` give that box's origin, its `width` and `height` its column and row
counts, and its `volume` the input shape's number of nonzero cells. The rules
move the output snapshot's `x` and `y` to the output bounding box's origin, set
its `width` and `height` to that box's size, and set its `volume` to the output
shape's number of nonzero cells. These offsets are already applied in the
output snapshot; do not apply them a second time during placement.

### Each dataset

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
its row 7 is 0, 2, 2 rather than 2, 2, 0. The class takes the standard entries
`x`, `y`, `width`, `height`, `orientation`, and `volume` first, in that order,
where `width` and `height` are the column and row counts of the pattern's box,
the nonzero bounding box of its input mask, and `volume` the number of its
nonzero cells, and then `color` and `period`, the
number of rows after which the pattern starts over, as scalars, with no parts
list or canvas size. Each implementation passes `width` and
`height` right after `y`, such as `width=3, height=6` for the first training
input.
`period` is the smallest number of rows such that every row of the box equals
the row that many rows below it, wherever that row is still inside the box;
like `height`, it is measured on the pattern's own box rather than the canvas.
The class, like every class, takes `grid` first and then `kind` as an
optional parameter, here with the default `default`, which names no geometry,
but every implementation passes its object's kind there: `kind=l9100` for
each pattern, as in
`grid=[[0, 1, 0], [1, 1, 0], [0, 1, 0], [0, 1, 1], [0, 1, 0], [1, 1, 0]], kind=l9100, x=0, y=0, width=3, height=6, orientation=0, volume=9, color=1, period=4`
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
input and output. The `output_x`/`output_y` fields record the grown pattern's
nonzero bounding-box origin, equal to `output_value.x`/`output_value.y`, and
each output state's `width` and `height` are the grown pattern's bounding box.
`output_canvas` is `EXACT`: the composed canvas starts at the input's 6 by 3
dimensions and grows only to retain the pattern placed down to row 8, giving
the 9 by 3 outputs, while `FIT` would crop the empty right column of the third
training output. Orientation is 0 in both states because the pattern is not
turned. The test pair follows the training pairs at the same level and is
annotated by the same rules. The guard's kind and the implementations' kinds
are bare words, so the class default `'default'` and the message of the
validation rule below are the dataset's only quotes.

The declarations open with the validation rule
`if any cell in $Object.grid.flat(): cell not in [0, $Object.color@first]:`,
which holds every pattern to its own color: each cell of its grid is `0`, a
cell of its box that the pattern does not cover, or its `color`. The rule below
recolors the whole pattern to 2, which keeps its shape only when every cell is
the pattern's. A pattern whose grid holds another color, because it merges two
objects or its `color` names the wrong one, runs the body,
`throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color@first}}'`,
and stops the run. It reads the input color with `@first`, because that rule
recolors the pattern to 2, and the live color would no longer match the grid.
Every pattern of the dataset holds only its own color, so the rule throws for
none of them, and every snapshot is unchanged.

`dataset.0ca9ddb6.json` annotates the three training pairs from
`data\training\0ca9ddb6.json`, followed by its test pair and, at the user's
request, one synthesized use case, with sixteen point instances in total (2,
5, 3, 5, and 1 per pair).
Color-1 points gain color-7 orthogonal neighbors; color-2 points gain color-4
diagonal neighbors. Color-6 and color-8 points remain unchanged.
The class takes the standard entries `x`, `y`, `width`, `height`,
`orientation`, and `volume`, then `vertex_color`; every point is 1 by 1, so
each implementation passes `width=1, height=1` and `volume=1`.
The class, like every class, takes `grid` first and then `kind` as an
optional parameter, here with the default `default`, which names no geometry,
but every implementation passes its object's kind there: `kind=l7544` for
each point, as in
`grid=[[2]], kind=l7544, x=2, y=3, width=1, height=1, orientation=0, volume=1, vertex_color=2`,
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
`grid=[[3]], kind=unknown, x=4, y=4, width=1, height=1, orientation=0, volume=1, vertex_color=3`.
It matches neither branch. An unknown object is not drawn, so a third block,
`if $Object.kind is unknown:` with the body `$Object.volume is 0`, leaves it no
cell: its output state keeps its position, its 1 by 1 box, and its color with
`volume` 0, and its output mask and the pair's output are empty.
Kinds identify the geometry: `l7544` is a single point of a training color,
and every point keeps that kind in its output, its cross included.
Every instance mask retains the complete 9 by 9 canvas. The x/y metadata
records each mask's nonzero bounding-box origin. Native output snapshots carry
the shifted pattern origin, derived from the original point coordinates with
`@first` anchors, the pattern's size, equal to its output mask's bounding
box, and its volume, the output mask's number of nonzero cells. Orientation
is 0 in both states because the patterns are symmetric.
The test pair follows the training pairs at the same level, and the use case
follows the test pair, all annotated by the same rules. The guards' kind and
the implementations' kinds are bare words, so the class default `'default'` and
the message of the validation rule below are the dataset's only quotes.

The declarations open with the validation rule
`if $Object.grid is not [[$Object.vertex_color]]:`, which holds every point to
a single cell of its color: its grid must be the one-row, one-column list
`[[vertex_color]]`, and `is not` compares the two lists by their contents. The
markers' 3 by 3 cross assumes a 1 by 1 point. A larger object, or a point whose
`vertex_color` names another color, runs the body,
`throw 'Object grid {{$Object.grid}} is not one cell of color {{$Object.vertex_color}}'`,
and stops the run. No rule changes `vertex_color`, so the condition reads it
live. Every point of the dataset, the use case's included, is one cell of its
color, so the rule throws for none of them, and every snapshot is unchanged.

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
The class takes the standard entries `x`, `y`, `width`, `height`,
`orientation`, and `volume` first, then `color` as its only descriptive scalar,
with no partner color or canvas size. `width` and
`height`, the column and row counts of the stripe's bounding box, and `volume`,
the number of its nonzero cells, are 1, 3, and 3 for every stripe. The class,
like every class, takes `grid` first and then `kind` as an optional parameter,
here with the default `default`, which names no geometry, but every
implementation passes its object's kind there: `kind=l6953` for each stripe,
as in
`grid=[[3], [3], [3]], kind=l6953, x=0, y=0, width=1, height=3, orientation=0, volume=3, color=3`,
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
`grid=[[7], [7], [7]], kind=unknown, x=1, y=0, width=1, height=3, orientation=0, volume=3, color=7`.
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
input and output. The `output_x`/`output_y` fields record the stripe's
nonzero bounding-box origin, equal to `output_value.x`/`output_value.y`.
`output_canvas` is `EXACT` because each output keeps its input's canvas.
Orientation is 0 in both states because the stripes are vertical and not
turned. The test pair follows the training pairs at the same level, and the
use case follows the test pair, all annotated by the same rules. The guard's
kind and the implementations' kinds are bare words, so the class default
`'default'` and the message of the validation rule below are the dataset's only
quotes.

The declarations open with the validation rule
`if any cell in $Object.grid.flat(): cell not in [0, $Object.color@first]:`,
which holds every stripe to its own color: each cell of its grid is `0`, a cell
of its box that the stripe does not cover, or its `color`. The lookup rule
below maps one color to its partner, so a stripe needs one color. A stripe
whose grid holds another color, because it merges two objects or its `color`
names the wrong one, runs the body,
`throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color@first}}'`,
and stops the run. It reads the input color with `@first`, because that rule
recolors each stripe to its partner color, and the live color would no longer
match the grid. Every stripe of the dataset, the use case's included, holds
only its own color, so the rule throws for none of them, and every snapshot is
unchanged.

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
read. The class takes the standard entries `x`, `y`, `width`, `height`,
`orientation`, and `volume` first; `width` and `height`, the column and row
counts of the row's bounding box, and `volume`, the number of its nonzero
cells, are 3, 1, and 3 for every row. It then
takes `parts`, the colors of the row's cells from left to right, as
a list, such as `[4, 4, 4]` for the top row of the first training
input, as its only descriptive property, with no color, color count, or
canvas size, so no input property states whether the row is uniform. The class, like every class, takes `grid` first and then `kind` as
an optional parameter, here with the default `default`, which names no
geometry, but every implementation passes its object's kind there:
`kind=l3058` for each row, as in
`grid=[[4, 4, 4]], kind=l3058, x=0, y=0, width=3, height=1, orientation=90, volume=3, parts=[4, 4, 4]`,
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
zero; merging them reproduces each pair's input and output. The
`output_x`/`output_y` fields record the bar's nonzero bounding-box origin,
equal to `output_value.x`/`output_value.y`. A cleared row has no nonzero
output cell, so its fields record its explicit output position instead, the
row's unchanged origin. `output_canvas` is `EXACT`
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

The declarations open with the validation rule
`if $Object.parts is not [cell for cell in $Object.grid.flat() if cell is not 0]:`,
which holds every row's `parts`, the list that its fill rule reads, to the
nonzero cells of its grid in reading order: the list comprehension of
[NUC 92](../docs/nuc-0092.md) builds that list from the grid, and `is not` compares
the two lists by their contents. A row whose `parts` leave out, add, or reorder
a cell runs the body,
`throw 'Object parts {{$Object.parts}} are not the nonzero cells of grid {{$Object.grid}}'`,
and stops the run. Every row of the dataset lists its three cells, so the rule
throws for none of them, and every snapshot is unchanged.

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
the training pairs before the test pairs were read. The class takes `grid` first and the optional
`kind` second, then the standard entries `x`, `y`, `width`, `height`,
`orientation`, and `volume`, and no descriptive property, with no color, cell
list, or canvas size, because the rule needs none: the figure's cells travel
unchanged in its masks. `width` and `height`, the column
and row counts of the figure's bounding box, are 3 and 1 for the bars and 2
and 2 for the trominoes, and `volume`, the number of its nonzero cells, is 3
for both. Like every class, it takes `grid` first and then `kind`, here with
the default `default`, which names no geometry, but every implementation
passes its figure's kind there: `kind=l9100`, a single shape, for each figure,
as in
`grid=[[1, 1, 1]], kind=l9100, x=0, y=0, width=3, height=1, orientation=90, volume=3`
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
so the class default `'default'` and the message of the validation rule below
are the dataset's only quotes. `output_canvas` is `EXACT` because each training
output keeps its
input's 3 by 3 canvas, including the empty top row that `FIT` would crop from
every one of them. Orientation is the direction each figure points, the same
in both states because no figure turns: 90 for the bars, horizontal lines
without a head; 135 and 45 for the trominoes, corners that point toward their
vertex, the bottom-right cell of the third figure's box and the top-right cell
of the fourth's; and 0 for the test pairs' vertical 2-cell bar and single
cell. The test pairs follow the training pairs at the same level and are
annotated by the same rules.

The declarations open with the validation rule
`if $Object.grid.length is not $Object.height or any row in $Object.grid: row.length is not $Object.width:`,
which holds every figure's grid to its box: `height` rows of `width` cells
each. The rule below moves the box one row down, and the figure's cells move
with it. A grid of another size, cropped wrongly or from another object, runs
the body,
`throw 'Object grid {{$Object.grid}} does not have {{$Object.height}} rows of {{$Object.width}} cells'`,
and stops the run. No rule changes `width` or `height`, so the condition reads
them live. Every figure of the dataset fills its box, so the rule throws for
none of them, and every snapshot is unchanged.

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
kind its code. The class takes the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, where `width` and `height` are the
column and row counts of the block's bounding box and `volume` the number of
its nonzero cells, 3, 3, and 5 in every pair, and `kind` as its only descriptive
property, such as `kind=l4262` for the first training input, with no color,
parts list, or canvas size. Like every class, it takes `grid`
first and then `kind` as an optional parameter, here with the default
`default`, which names no geometry, but every implementation passes its
block's kind, so no instance takes the default, the input state names the
shape, or its lack of a known one, and no input property names the code. One
class serves every shape because the solver reads output states with
`Object[:]`, which lists no instance of a subclass. Kinds identify the geometry:
`l4262` is the hollow diamond with a filled corner and `l3743` the square with
a diagonal tail, while `l2404` is a diagonal cross and `l1707` an orthogonal
cross, the two crosses that `dataset.0ca9ddb6.json` draws around its points.
A block that shows none of these four shapes, under any turn or mirror, is
constructed with `kind=unknown`, a block of unknown shape. Every block of the
ten original pairs takes one of the four shapes, so the use case, the
dataset's last pair, shows one: a T of five color-5 cells, the full top row
and the two cells below its middle, which has its center filled, no 2 by 2
square, and only two corners, so it is none of the four shapes. Its
implementation is
`ocea1436b7283 is Object(grid=[[5, 5, 5], [0, 5, 0], [0, 5, 0]], kind=unknown, x=0, y=0, width=3, height=3, orientation=0, volume=5)`,
and its output is the single background cell `[[0]]`.
Two unconditional class-level rules shrink the block to the output point's
size, `width` 1 and `height` 1, and no rule changes `kind`: at the user's
request, each output state keeps its block's kind, so the kind names the
shape whose code the point shows, `unknown` for the use case, while `width`
and `height` give the point's own 1 by 1 size. Five `if` cases then introduce
one property, `fill_color`, which is absent before the rules run. Each case
selects the blocks of one kind with the comparison `is` of
[NUC 86](../docs/nuc-0086.md) and gives their point that kind's code, so each
code is stated once: `if $Object.kind is l4262:` sets `$Object.fill_color is 1`,
and the cases for `l2404`, `l3743`, and `l1707` set 2, 3, and 6. The fifth
case, `if $Object.kind is unknown:`, gives a block of unknown shape the
background color 0, which the use case's point takes. The conditions read the
kind without an `@first` anchor, because no rule rewrites it; conditions
anchored with `@first` give the same states, whatever the order of the rules
and the instances. A kind that no case names, such as the default `default`
of an implementation that leaves out `kind`, or an invented kind such as
`l5555`, gets no `fill_color` at all, and the rules raise no error, so the run
goes on; its input and output states both carry that kind.
The default applies to no pair, and `unknown` only to the use case.
`$Object.volume is 0 if $Object.fill_color is 0 else $Object.width * $Object.height`, a
conditional expression of [NUC 59](../docs/nuc-0059.md) whose condition uses
the comparison `is`, counts a colored point's single cell and gives a point of
color 0 none, as `dataset.25d8a9c8.json` empties a cleared row: such a point
has the `volume` 0 that `measure` counts in its all-zero output mask, and it
keeps its `x`, `y`, and 1 by 1 `width` and `height`. A point without
`fill_color`, whose kind no case names, takes the `else` branch and counts one
cell. The workbench asks for no drawing of an object whose `volume` is 0
([Checks](#checks)), so a block of kind `unknown` needs none, a turned copy
included, while a block whose kind no case names passes whenever the agent
draws a single cell, of any color.
The rules create no other properties, so each output state of the eleven
pairs adds only `fill_color` to its input state's keys, and they leave `x` and
`y` unchanged because the point sits at the block's origin, 0 and 0 in every
pair. The training pairs show each shape in one orientation
only, so they leave open whether a turn changes its code, while
[synthesis](#synthesis) turns training blocks a quarter turn clockwise, so
turned blocks reach the rules in every run that uses it. A kind names the
block's geometry whatever its
turn, and the orientation carries the turn, as the trominoes of
`dataset.25ff71a9.json` share `l9100` at 135 and 45 and the genesis corners
keep `l6747` at every orientation. A turned hollow diamond therefore stays
`l4262`, with its filled corner at the top right after a quarter turn, and a
turned square with a tail stays `l3743`, with its square at the bottom right
and its tail at the top left; each takes the turn as its orientation, 90 after
a quarter turn, and keeps its shape's code. The crosses look the same after
any quarter turn, so they keep `l2404` and `l1707` at orientation 0. The four
shape cases thus hold one code per shape, the four that the training pairs
show, and none per turn. Native snapshots start with the pair's
`canvas_width` and `canvas_height`, and output snapshots are captured with the
pair's implementation followed by `Object[:]`. Input masks retain each pair's
full-size input canvas, and output masks the complete output; merging them
reproduces each pair's input and output. In each original pair, the output
mask's nonzero bounding box, the single cell at 0 and 0, equals the output
state's `x`, `y`, `width`, and `height`, and each mask's number of nonzero
cells, 5 in the input and 1 in the output, equals its state's `volume`. The
use case's output mask, `[[0]]`, has no nonzero cell, so its state, with
`fill_color` 0 and `volume` 0, records the point's explicit 1 by 1 box at the
origin. The kinds of the cases and of the implementations are bare words,
`unknown` included, so the class default `'default'` and the message of the
validation rule below are the dataset's only quotes.
`output_canvas` is `FIT` because each training output is cropped to its single
cell instead of keeping the 3 by 3 input canvas. The solver's `FIT` crop,
`frame` in `src/domain/canvas.ts`, turns a composed grid without a nonzero cell into an empty
grid, so for the use case it would compose `[]`, where the pair records the
single background cell `[[0]]`. Orientation is 0 in both states of every
pair, because each block, the use case's T included, reads 0 by the shape
convention, being neither a line, a corner, nor a chevron, no block is turned,
and the rules leave `orientation` unchanged, so each point keeps 0. The test
pairs follow the training pairs at the same level, and the use case follows
the test pairs, all annotated by the same rules.

The declarations open with the validation rule
`if any cell in $Object.grid.flat(): any other in $Object.grid.flat(): cell is not 0 and other is not 0 and cell is not other:`,
which holds every block to one color: the class has no color to compare with,
so two nested quantifiers of [NUC 62](../docs/nuc-0062.md) ask whether two of
its nonzero cells differ. A block's shape decides its kind, and a shape is one
color's cells. A block whose grid holds two colors runs the body,
`throw 'Object grid {{$Object.grid}} contains more than one color'`, and stops
the run. Every block of the dataset, the use case's included, is one color, so
the rule throws for none of them, and every snapshot is unchanged.

`dataset.28bf18c6.json` annotates the three original training pairs from
`data\training\28bf18c6.json`, followed by its test pair, one shape instance
per pair, four in total. Every input retains its original 8 by 8 canvas and
3 by 3 shape, including its color and position. Each
shape is left-right asymmetric, so the pairs distinguish repeating from
mirroring. Each output places two copies of the shape's crop side by side on a
new canvas twice as wide as the crop: the original 3 by 6 output. The class
takes `grid` first and the optional `kind` second, then the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, in that order, where `width` and `height`
are the column and
row counts of the shape's box, the nonzero bounding box of its input mask, 3
and 3 in every pair, and `volume` the number of its nonzero cells, and
then `color`; each implementation passes `width`
and `height` right after `y`, as `width=3, height=3` in every pair.
Like every class, it takes `grid` first and then `kind`, here with the default
`default`, which names no geometry, but every implementation passes its
shape's kind there: `kind=l9100` for each shape, as in
`grid=[[8, 8, 0], [0, 8, 0], [8, 8, 8]], kind=l9100, x=1, y=1, width=3, height=3, orientation=0, volume=6, color=8` for
the first training input, so no instance takes the default. One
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
bare words, so the class default `'default'` and the message of the validation
rule below are the dataset's only quotes.
Orientation is 0 in both states because the shapes are not rotated.
The test pair follows the training pairs at the same level and is annotated
by the same rules.

The declarations open with the validation rule
`if any cell in $Object.grid.flat(): cell not in [0, $Object.color]:`, which
holds every shape to its own color: each cell of its grid is `0`, a cell of its
box that the shape does not cover, or its `color`. The rules below repeat the
shape in its `color`, so every cell must be that color. A shape whose grid
holds another color, because it merges two objects or its `color` names the
wrong one, runs the body,
`throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color}}'`,
and stops the run. No rule changes `color`, so the condition reads it live.
Every shape of the dataset holds only its own color, so the rule throws for
none of them, and every snapshot is unchanged.

`dataset.3aa6fb7a.json` annotates the two original training pairs from
`data\training\3aa6fb7a.json`, in order, followed by its test pair at the same
level, in the single canonical `src\dataset\dataset.3aa6fb7a.json`, nine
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
`grid` first and the optional `kind` second, then the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, in that order, where `width` and `height`
are the column and row counts
of the object's box, the nonzero bounding box of its input mask, 2 and 2 for
every corner, and `volume` the number of its nonzero cells, 3, and then `color`,
8 for every object; each implementation
passes `width=2, height=2` right after `y`. Like every class, it takes `grid`
first and then `kind`, here with the
default `default`, which names no geometry, but every implementation passes
its object's kind there: `kind=l6747` for the nine corners, as in
`grid=[[8, 0], [8, 8]], kind=l6747, x=1, y=1, width=2, height=2, orientation=225, volume=3, color=8`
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
default applies to no pair. Native
snapshots start with the pair's `canvas_width` and `canvas_height`; input
states run the class alone, and output states run each pair's implementations
together with all declarations, followed by `Object[:]`. Kinds identify the
geometry: `l6747` is a corner, as in `dataset.core.json` and
`dataset.extension.json`, which keeps that kind with its inside marker.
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
words, with no quoted string but the validation message, and the
implementations pass their kinds as bare words too, so the class default
`'default'` and the message of the validation rule below are the dataset's only
quotes. The test pair follows the training pairs at the same level and is
annotated by the same rules.

The declarations open with the validation rule
`if not exactly 1 cell in $Object.grid.flat(): cell is 0:`, which holds every
corner's 2 by 2 box to exactly one empty cell, the cell that its color-1 marker
fills: the counting quantifier `exactly COUNT NAME in COLLECTION: CONDITION` of
[NUC 176](../docs/nuc-0176.md) counts the grid's `0` cells, and `not` negates
it. A box with no empty cell, or with more than one, runs the body,
`throw 'Object grid {{$Object.grid}} does not have exactly one empty cell for its marker'`,
and stops the run. Every corner of the dataset is three cells of a 2 by 2 box,
so the rule throws for none of them, and every snapshot is unchanged.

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
takes `grid` first and the optional `kind` second, then the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, and no descriptive property, with no
color, parts list, or canvas size, because the rule needs none: the mosaic's
cells travel in its masks, and its turn is its orientation.
`width` and `height`, the column and row counts of the mosaic's bounding box,
and `volume`, the number of its nonzero cells, are 3, 3, and 9 for every
mosaic. Like every class, it takes `grid` first and then `kind`, here with
the default `default`, which names no geometry, but every
implementation passes its mosaic's kind there: `kind=l9100`, a single shape,
for the five mosaics, as in
`grid=[[2, 2, 1], [2, 1, 2], [2, 8, 1]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9`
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
words, so the class default `'default'` and the message of the validation rule
below are the dataset's only quotes. `output_canvas` is `EXACT` because each
output keeps its input's 3
by 3 canvas; with no zero cell to crop, `FIT` would frame the same grids.
Orientation is 0 in every input state, where the mosaic is not turned, and
180 in every output state. The test pair follows the training pairs at the
same level and is annotated by the same rules.

The declarations open with the validation rule
`if $Object.grid.length is not $Object.height or any row in $Object.grid: row.length is not $Object.width:`,
which holds every mosaic's grid to its box: `height` rows of `width` cells
each. The rule below turns the mosaic half a turn inside its box. A grid of
another size, cropped wrongly or from another object, runs the body,
`throw 'Object grid {{$Object.grid}} does not have {{$Object.height}} rows of {{$Object.width}} cells'`,
and stops the run. No rule changes `width` or `height`, so the condition reads
them live. Every mosaic of the dataset fills its box, so the rule throws for
none of them, and every snapshot is unchanged.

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
training pairs before the test pairs were read. The class takes the standard
entries `x`, `y`, `width`, `height`, `orientation`, and `volume`, where
`width` and `height` are the column and row counts of the pattern's box and
`volume` the number of its nonzero cells, followed by `points`, the
`[column, row]` canvas position of each of the pattern's cells in reading
order, as a list, such as `[[0, 0], [2, 0], [1, 1], [0, 2], [2, 2]]` for the
first training input. It takes no color, canvas size, symmetry
flag, or output color, so no input property states the symmetry or the
answer; the rules read the canvas's width from the solver's
`canvas_width`, not the pattern's own `width`. Like every class, it takes `grid`
first and then `kind` as an optional parameter, here with the default
`default`, which names no geometry, but every implementation passes its
pattern's kind there, `kind=l9100` for the eight patterns, so no instance
takes the default. One class-level `if` case,
`if $Object.kind is l9100:`, selects the patterns of kind `l9100`, and the rules of
its body shrink the pattern to
the output point's size, `width` 1 and `height` 1, and introduce two
properties, absent before the rules run.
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
them reproduces each pair's
input and output. The `output_x`/`output_y` fields record the cell's nonzero
bounding-box origin, equal to `output_value.x`/`output_value.y`, and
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

The declarations open with the validation rule
`if $Object.points.length is not $Object.volume@first:`, which holds every
pattern's `points`, the list that the symmetry rule reads, to one point per
cell: as many points as its input `volume`, the number of nonzero cells in its
grid. It reads the input volume with `@first`, because the rule below sets the
output volume to 1. A pattern whose `points` leave out or add a cell runs the
body,
`throw 'Object points {{$Object.points}} do not list the {{$Object.volume@first}} cells of grid {{$Object.grid}}'`,
and stops the run. Every pattern of the dataset lists each of its cells once,
so the rule throws for none of them, and every snapshot is unchanged.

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
a color. The class takes the standard entries
`x`, `y`, `width`, `height`, `orientation`, and `volume` first; `width` and
`height`, the column and row counts of the block's bounding box, are 3 and 3
for every block, with or without zero cells, while `volume`, the number of its
nonzero cells, is 8 with one zero cell and 9 without. It then takes `parts`, a
flat list of the block's nonzero cell colors in reading order, such as
`[4, 4, 8, 6, 4, 3, 6, 3]` for the first training input, as its only
descriptive property, with no other count, histogram, fill color, or canvas
size, so no input property names a color's count or the fill color. Like every class, it takes `grid` first and then `kind` as an
optional parameter, here with the default `default`, which names no geometry,
but every implementation passes its block's kind there, `kind=l9100` for the
four blocks, so no instance takes the default. One class-level `if` case,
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
3 by 3 output; merging them reproduces each pair's input and output. The
`output_x`/`output_y` fields record the fill's nonzero bounding-box origin,
equal to `output_value.x`/`output_value.y`. `output_canvas` is `EXACT` because
each output keeps its input's canvas. Orientation is 0 in both states because
no block is rotated and the fill is symmetric. The test pair follows the
training pairs at the same level and is annotated by the same rules.

The declarations open with the validation rule
`if $Object.parts is not [cell for cell in $Object.grid.flat() if cell is not 0]:`,
which holds every block's `parts`, the list that its mode rule reads, to the
nonzero cells of its grid in reading order: the list comprehension of
[NUC 92](../docs/nuc-0092.md) builds that list from the grid, and `is not` compares
the two lists by their contents. A block whose `parts` leave out, add, or
reorder a cell runs the body,
`throw 'Object parts {{$Object.parts}} are not the nonzero cells of grid {{$Object.grid}}'`,
and stops the run. Every block of the dataset lists its eight or nine nonzero
cells, so the rule throws for none of them, and every snapshot is unchanged.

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
The class takes the standard entries `x`, `y`, `width`, `height`,
`orientation`, and `volume`, in that order, where `width` and `height` are the
column and row counts of the block's bounding box, the nonzero bounding box of
its input mask, and `volume` the number of its nonzero cells, with no color,
parts list, or canvas size; each implementation passes
`width` and `height` right after `y`, such as `width=3, height=2` for the
second training input, and the rules read the canvas's size from the solver's
`canvas_width` and `canvas_height`. Like every class, it also takes `grid` first and then `kind`
as an optional parameter, here with the default
`default`, which names no geometry, but every implementation passes its
block's kind there, `kind=l9100` for the three blocks, so no instance takes
the default. One class-level `if` case,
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
output. The `output_x`/`output_y` fields record the turned block's nonzero
bounding-box origin, equal to `output_value.x`/`output_value.y`.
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

The declarations open with the validation rule
`if $Object.grid.length is not $Object.height or any row in $Object.grid: row.length is not $Object.width:`,
which holds every block's grid to its box: `height` rows of `width` cells each.
The rules below turn the block half a turn and move its box across the canvas.
A grid of another size, cropped wrongly or from another object, runs the body,
`throw 'Object grid {{$Object.grid}} does not have {{$Object.height}} rows of {{$Object.width}} cells'`,
and stops the run. No rule changes `width` or `height`, so the condition reads
them live. Every block of the dataset fills its box, so the rule throws for
none of them, and every snapshot is unchanged.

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
standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`, in
that order, where `width` and `height` are the column and row counts of the
block's box, the nonzero bounding box of its input mask, and `volume` the
number of its nonzero cells, 3, 3, and 9 in every pair, with no
color, parts list, or canvas size, because the rules need none: the block's
cells travel in its masks. Its class declaration is that of
`dataset.6150a2bd.json`. Like every class, it takes `grid` first and then `kind` as an optional
parameter, here with the default `default`, which
names no geometry, but every implementation passes its block's kind there, so
no instance takes the default: each implementation passes its block's `grid`
and then `kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9`.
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
reaches it. It reads the input width with `@first`, because that rule doubles
it. A block that stops short of the edge runs the body,
`throw 'Object grid {{$Object.grid}} does not reach the right edge of the canvas'`,
and stops the run. Every block of the dataset fills its 3 by 3 canvas, so the
rule throws for none of them, and every snapshot is unchanged.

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
the mosaic's `width`, which spans the canvas. The class takes `grid` first and the optional
`kind` second, then the standard entries `x`, `y`, `width`, `height`,
`orientation`, and `volume`, in that order, where `width` and `height` are the
column and row counts of the mosaic's
box, the nonzero bounding box of its input mask, and `volume` the number of its
nonzero cells, 3, 3, and 9 in every pair, and then `parts`, a flat list
of the mosaic's nonzero cell colors in reading
order, as in `dataset.5582e5ca.json`, such as `[2, 2, 2, 3, 2, 3, 3, 3, 3]`
for the first training input, as its only descriptive property, with no color
list, color count, line direction, or canvas size, so no input property names
the count or the line. Like every class, it takes `grid`
first and then `kind` as an optional parameter, here with the default
`default`, which names no geometry, but every implementation passes its
mosaic's kind, so no instance takes the default. Each implementation
passes its mosaic's `grid` first, `kind=l9100` second, and `width=3, height=3`
right after `y`, as in
`of30b9a69fe75 is Object(grid=[[2, 2, 2], [3, 2, 3], [3, 3, 3]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9, parts=[2, 2, 2, 3, 2, 3, 3, 3, 3])`
for the first training input. Two `if` cases turn a mosaic of kind `l9100`,
and no other object, into the line: the first, `if $Object.kind is l9100:`, holds
three rules, and the second,
`if $Object.kind is l9100 and $Object.orientation is 90:`, holds one. The
three rules share one case because separate `if` cases with the same condition
text replace each other. Both conditions read the live kind, which never
changes, because no rule assigns `kind`, so each mosaic keeps its input kind in
its output, and the second holds once the lookup has turned the orientation
to 90. In the first case, `$Object.fill_color is 5` introduces `fill_color`,
which is absent before the rules run, because the line is gray whatever the
mosaic's colors.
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

The declarations open with the validation rule
`if $Object.parts is not [cell for cell in $Object.grid.flat() if cell is not 0]:`,
which holds every mosaic's `parts`, the list that its color-count rule reads,
to the nonzero cells of its grid in reading order: the list comprehension of
[NUC 92](../docs/nuc-0092.md) builds that list from the grid, and `is not`
compares the two lists by their contents. A mosaic whose `parts` leave out,
add, or reorder a cell runs the body,
`throw 'Object parts {{$Object.parts}} are not the nonzero cells of grid {{$Object.grid}}'`,
and stops the run. Every mosaic of the dataset lists its nine cells, so the
rule throws for none of them, and every snapshot is unchanged.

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
left-right mirror image. The class takes `grid` first, the optional `kind` second, and then only
the standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`,
in that order, where `width`
and `height` are the column and row counts of the block's box, the nonzero
bounding box of its input mask, and `volume` the number of its nonzero cells,
3, 3, and 9 in every pair, with no color,
parts list, or canvas size, because the rules need none: the block's cells
travel in its masks. Like every class, it takes `grid` first and then `kind` as an
optional parameter, here with the default `default`,
which names no geometry, but every implementation passes its object's kind,
so no instance takes the default. Its declaration is that of
`dataset.6d0aefbc.json`, and each implementation passes its block's `grid`
and then `kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9`. One `if`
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
reaches it. It reads the input height with `@first`, because that rule doubles
it. A block that stops short of the edge runs the body,
`throw 'Object grid {{$Object.grid}} does not reach the bottom edge of the canvas'`,
and stops the run. Every block of the dataset fills its 3 by 3 canvas, so the
rule throws for none of them, and every snapshot is unchanged.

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
which no turn does. The class takes `grid` first, the optional `kind` second, and then only the
standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`, in
that order, where `width`
and `height` are the column and row counts of the mosaic's box, the nonzero
bounding box of its input mask, and `volume` the number of its nonzero cells,
3, 3, and 9 in every pair, so each implementation passes
`width=3, height=3` right after `y`. Like every
class, it takes `grid` first and then `kind` as an optional parameter, here
with the default `default`, which names no geometry, but every implementation
passes its mosaic's grid first and its kind second, `kind=l9100`, so no
instance takes the default. It takes no descriptive property,
with no color, parts list, or canvas size, because the rule needs none: the
mosaic's cells travel in its masks, and its box gives its mirror axis. One `if` case, `if $Object.kind is l9100:`, whose condition reads
the kind without an `@first` anchor because no rule rewrites it, gives every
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
corner, a diagonal that turns rows into columns only in a square. A box of
other proportions runs the body,
`throw 'Object grid {{$Object.grid}} is not square'`, and stops the run. No
rule changes `width` or `height`, so the condition reads them live. Every
mosaic of the dataset fills its 3 by 3 canvas, so the rule throws for none of
them, and every snapshot is unchanged.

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
were read. The class takes only the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, in that order, where `width` and
`height` are the column and row counts of the pattern's box, the nonzero
bounding box of its input mask, from 1 by 1 to 3 by 3, and `volume` the
pattern's number of cells, which the rules of `dataset.d631b094.json` and
`dataset.9565186b.json` also read. It takes no descriptive property, with no
color, parts list, or canvas size: every pattern is color 1,
which the rules never read. Like every class, it takes `grid` first and then `kind` as an
optional parameter, here with the default `default`, which
names no geometry, but every implementation passes its pattern's kind, so no
instance takes the default. Each implementation passes the grid first, the
kind second, and `width` and `height` right after `y`, such as
`grid=[[1]], kind=l9100, x=0, y=1, width=1, height=1, orientation=0, volume=1` for the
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
place. A pattern of more cells runs the body,
`throw 'Object grid {{$Object.grid}} holds more than one cell beyond a full row'`,
and stops the run. No rule changes `volume`, so the condition reads it live.
Every pattern of the dataset holds one to four cells on its 3 by 3 canvas, so
the rule throws for none of them, and every snapshot is unchanged.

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
takes `grid` first and the optional `kind` second, then the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, in that order, where `width` and
`height` are the column and row counts of the pattern's box, the nonzero
bounding box of its input mask: 3 and 2 for the first and second training
patterns and the test pattern, and 1 and 2 for the third training pattern;
`volume` is the number of the pattern's
cells. It takes no descriptive property, with
no color, parts list, or canvas size, because the rules need none: the
pattern's cells travel in its masks, and the rules read the canvas's height
from the solver's `canvas_height`. Each implementation passes the pattern's
grid first, its kind second, and `width` and `height` right after `y`, such as
`grid=[[1, 1, 0], [1, 1, 1]], kind=l9100, x=0, y=0, width=3, height=2, orientation=0, volume=5` for the
first training input. The class defaults `kind` to `default`, which names no
geometry, but every implementation passes its pattern's kind, `l9100`, so no
instance takes the default.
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
pair's grid, and merging them reproduces each pair's input and output. The
`output_x`/`output_y` fields
record the figure's nonzero bounding-box origin, 0 and 0 in the first
training pair, 2 and 1 in the third, and 0 and 1 in the second and the test
pair, equal to `output_value.x`/`output_value.y`, and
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

The declarations open with the validation rule
`if $Object.grid.length is not $Object.height@first or any row in $Object.grid: row.length is not $Object.width:`,
which holds every pattern's grid to its box: `height` rows of `width` cells
each. The rule below grows the box down over the mirrored copy, which reverses
the grid's rows. A grid of another size, cropped wrongly or from another
object, runs the body,
`throw 'Object grid {{$Object.grid}} does not have {{$Object.height@first}} rows of {{$Object.width}} cells'`,
and stops the run. It reads the input height with `@first`, because that rule
grows it; no rule changes `width`, so the condition reads it live. Every
pattern of the dataset fills its box, so the rule throws for none of them, and
every snapshot is unchanged.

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
test pair was read. The class takes `grid` first and the optional `kind` second, then the standard
entries `x`, `y`, `width`, `height`, `orientation`, and `volume`, then `color`
as its only descriptive scalar, as in `dataset.9af7a82c.json`, with no
parts list, histogram, rank, output color, or canvas size, so no input
property names the kept color. The class defaults `kind` to
`default`, which names no geometry, but every implementation passes its region's
grid first and its kind second, `kind=l9100`, so no instance takes the default.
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
reproduces each pair's input and output. The `output_x`/`output_y` fields
record the region's nonzero bounding-box origin, unchanged from its input and
equal to `output_value.x`/`output_value.y`. `output_canvas` is `EXACT` because
each output keeps its input's 3 by 3 canvas; with no zero cell to crop, `FIT`
would frame the same grids. Orientation is the direction each region points,
the same in both states because a region keeps its cells when it turns gray:
315 and 135 for the first training pair's color-2 and color-8 regions,
corners that point toward the top-left and bottom-right vertices of their
boxes; 90 for the five horizontal rows of 2 or 3 cells, lines without a head;
and 0 for the vertical lines, the single cells, the T and C shapes, and the
regions split into separate cells. The test pair follows the training pairs at
the same level and is annotated by the same rules.

The declarations open with the validation rule
`if any cell in $Object.grid.flat(): cell not in [0, $Object.color@first]:`,
which holds every region to its own color: each cell of its grid is `0`, a cell
of its box that the region does not cover, or its `color`. The rule below
recolors every region that another region outnumbers, so each region must be
one color's cells. A region whose grid holds another color, because it merges
two objects or its `color` names the wrong one, runs the body,
`throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color@first}}'`,
and stops the run. It reads the input color with `@first`, because that rule
recolors those regions to 5, and the live color would no longer match the grid.
Every region of the dataset holds only its own color, so the rule throws for
none of them, and every snapshot is unchanged.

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
class takes `grid` first and the optional `kind` second, then the standard entries `x`, `y`,
`width`, `height`, `orientation`, and `volume`, where `width` and `height` are
the column and row counts of the
region's bounding box, 1 to 4 each, and `volume` the region's number of cells,
followed by `color` as a scalar. The class defaults `kind` to `default`,
which names no geometry, but every implementation passes its region's grid
first and its kind second, `kind=l9100`, so no instance takes the default.
The first class-level conditional, its validation rule,
`if any cell in $Object.grid.flat(): cell not in [0, $Object.color]:`,
holds every region to its own color, whatever its kind: `flat()` lists the
grid's cells, and the quantifier `any cell in ...: ...` of
[NUC 62](../docs/nuc-0062.md) asks whether one of them is neither `0`, a cell
of the box that the region does not cover, nor the region's `color`, with the
membership test `not in` of [NUC 97](../docs/nuc-0097.md). It states the
offending cell rather than counting the grid's colors, as its first form did
with `$Object.grid.flat().filter(cell => cell is not 0).distinct().length > 1`,
and it also catches a one-color region whose `color` names another color,
which would become a bar of the wrong color. No rule changes `color`, so the
condition reads it live. A region with such a cell runs the body, which throws
a message that explains the error and shows the grid and the color,
`'Object grid {{$Object.grid}} contains a color other than {{$Object.color}}'`,
and stops the run, so a region that merges two colors never becomes one bar.
A region of color 2 with the grid `[[2, 2], [2, 3]]` throws
`Object grid [[2,2],[2,3]] contains a color other than 2`. Its double braces
interpolate the grid as an f-string's braces do:
[NUC 187](../docs/nuc-0187.md) reads `{{expression}}` in a quoted string as
[NUC 177](../docs/nuc-0177.md)'s f-strings read `{expression}`, and
[NUC 178](../docs/nuc-0178.md) writes an interpolated list as JSON, so each
row keeps its brackets. A template literal or `+` would join every cell with
a comma, as `2,2,2,3`, which loses the rows. The message is the dataset's only quote
besides the class default `'default'`. Every region of the dataset holds only its own color, so the rule
throws for none of them, and every snapshot is unchanged.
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
invented kind, keeps its input state, and the rules raise no error unless its
grid holds a color other than its own.
Kinds identify the geometry: `l9100` is a single shape, as in
`dataset.28bf18c6.json`, which each region keeps as its bar's kind. Input
masks retain each pair's full-size, zero-padded input canvas; output masks
retain each pair's full-size output canvas padded with `0` outside the bar. The
`output_x`/`output_y` fields record the bar's nonzero bounding-box world origin,
equal to `output_value.x`/`output_value.y`, not offsets to apply again, and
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
class takes the standard entries `x`, `y`, `width`, `height`, `orientation`, and
`volume`, where `width` and `height` are the column and row counts of the
object's box and `volume` the number of its nonzero cells, each 1, and no
descriptive property, with no color, column list, or canvas
size: every marker is gray, which the rules never read, and the
marker's column is its `x`. Like every class, it takes `grid` first and then `kind` as an
optional parameter, here with the default `default`, which
names no geometry, but every implementation passes its object's kind,
`kind=l7544` for each marker, as in
`oa98bf6900c1c is Object(grid=[[5]], kind=l7544, x=2, y=0, width=1, height=1, orientation=0, volume=1)`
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
`0` outside the bar; merging them reproduces each pair's input and output. The
`output_x`/`output_y` fields record the bar's nonzero bounding-box origin, the
left end of its marker's row, equal to `output_value.x`/`output_value.y`, and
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
would claim that row too. A marker that shares its row runs the body,
`throw 'Object grid {{$Object.grid}} shares row {{$Object.y}} with another object'`,
and stops the run. The condition reads the population, so it is tested again as
each instance is added, and the instance that first shares a row throws. No
rule changes `y`, so the condition reads it live. Every pair of the dataset
holds one marker in each row, so the rule throws for none of them, and every
snapshot is unchanged.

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
class takes the standard entries `x`, `y`, `width`, `height`, `orientation`,
and `volume`, in that order, where `width` and `height` are the column and
row counts of the object's box and `volume` the number of its nonzero cells,
each 1, and no descriptive property, with no color or canvas
size: every object has color 2, which the rules never read.
Like every class, it takes `grid` first and then `kind` as an optional
parameter, here with the default `default`, which names no geometry, but
every implementation passes its object's kind. Each implementation
passes its object's `grid` first, `kind=l7544` second, and `width=1, height=1`
right after `y`, such as
`grid=[[2]], kind=l7544, x=1, y=1, width=1, height=1, orientation=0, volume=1` for the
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
reproduces each pair's input and output. The
`output_x`/`output_y` fields
record the figure's nonzero bounding-box origin, equal to
`output_value.x`/`output_value.y`, and
`output_value.width`/`output_value.height` equal its size, so the solver
places each crop without a negative offset or a grown canvas.
`output_canvas` is `EXACT` because each output keeps its input's 3 by 5
canvas, while `FIT` would crop every output to its corners, such as the
single cell of the second training output. Orientation is 0 in both states
because the point is symmetric and the figure is not turned: its corner
colors keep their places on the canvas in every pair, so `corner_colors`, not
`orientation`, records them. The test pair follows the training pairs at the
same level and is annotated by the same rules.

The declarations open with the validation rule
`if $Object.grid.flat().length is not 1:`, which holds every point to a single
cell: the rules below place its four colored corners one cell away from a 1 by
1 point. A grid of more cells runs the body,
`throw 'Object grid {{$Object.grid}} is not one cell'`, and stops the run.
Every point of the dataset is one color-2 cell, so the rule throws for none of
them, and every snapshot is unchanged.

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
takes, like every class, `grid` first and the optional `kind` second, here
with the default
`default`, which names no geometry, then the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, and then `color` as its only
descriptive scalar, as in
`dataset.0d3d703e.json`, with no parts list, output color, or canvas
size, so no input property names the output color.
`width` and `height` are the column and row counts of the region's bounding
box, the nonzero bounding box of its input mask, from the single color-8 cell
of the second training pair, 1 by 1, to 5 columns by 3 rows, and `volume` is
the region's number of cells; each implementation passes the region's grid
first and its kind second, `kind=l9100` for every region, and `width` and
`height` right after `y`, such as
`grid=[[8, 8, 0, 0, 8], [0, 0, 0, 0, 8], [0, 0, 0, 0, 8]], kind=l9100, x=1, y=0, width=5, height=3, orientation=0, volume=5, color=8`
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
`grid=[[3, 0, 0], [3, 3, 0], [0, 3, 3]], kind=unknown, x=1, y=0, width=3, height=3, orientation=0, volume=5, color=3`.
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
merging them reproduces each pair's input and output. The
`output_x`/`output_y` fields record the region's nonzero bounding-box origin,
unchanged from its input and equal to `output_value.x`/`output_value.y`.
`output_canvas` is `EXACT` because each output keeps its input's canvas; with
no zero cell to crop, `FIT` would frame the same grids. Orientation is 0 in
both states because no region is turned. The test pair follows the training
pairs at the same level, and the use case follows the test pair, all annotated
by the same rules.

The declarations open with the validation rule
`if any cell in $Object.grid.flat(): cell not in [0, $Object.color@first]:`,
which holds every region to its own color: each cell of its grid is `0`, a cell
of its box that the region does not cover, or its `color`. The rule below
recolors a color-7 region as a whole, which keeps its shape only when every
cell is the region's. A region whose grid holds another color, because it
merges two objects or its `color` names the wrong one, runs the body,
`throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color@first}}'`,
and stops the run. It reads the input color with `@first`, because that rule
recolors color-7 regions to 5, and the live color would no longer match the
grid. Every region of the dataset, the use case's included, holds only its own
color, so the rule throws for none of them, and every snapshot is unchanged.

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
image. The class takes only the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume`, in that order, where `width` and
`height` are the column and row counts of the pattern's box, the nonzero
bounding box of its input mask: 2 and 3 for the first training pattern, 2 and 1
for the second, 1 and 1 for the third, and 3 and 3 for the test pattern;
`volume` is the number of the pattern's cells. Like
every class, it takes `grid` first and then `kind` as an optional parameter,
here with the default `default`, which names no geometry, but every
implementation passes its pattern's kind, `kind=l9100` for the four patterns,
so no instance takes the default. It takes no
descriptive property, with no color, parts list, or canvas size, because the
rules need none: the pattern's cells travel in its masks,
and the rules read the canvas's width from the solver's `canvas_width`. Each
implementation passes `width` and `height` right after `y`, such as
`grid=[[7, 0], [0, 7], [7, 7]], kind=l9100, x=1, y=0, width=2, height=3, orientation=0, volume=4` for the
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
merging them reproduces each pair's input and output. The
`output_x`/`output_y` fields record the figure's nonzero bounding-box origin,
1 and 0 in the first training pair, 1 and 1 in the second, 0 and 1 in the
third, and 0 and 0 in the test pair, equal to
`output_value.x`/`output_value.y`, and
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

The declarations open with the validation rule
`if $Object.grid.length is not $Object.height or any row in $Object.grid: row.length is not $Object.width@first:`,
which holds every pattern's grid to its box: `height` rows of `width` cells
each. The rule below grows the box right over the mirrored copy, which reverses
the grid's columns. A grid of another size, cropped wrongly or from another
object, runs the body,
`throw 'Object grid {{$Object.grid}} does not have {{$Object.height}} rows of {{$Object.width@first}} cells'`,
and stops the run. It reads the input width with `@first`, because that rule
grows it; no rule changes `height`, so the condition reads it live. Every
pattern of the dataset fills its box, so the rule throws for none of them, and
every snapshot is unchanged.

`dataset.d037b0a7.json` annotates the three original training pairs from
`data\training\d037b0a7.json`, in order, followed by its test pair, eleven
point instances in total (3, 3, 2, and 3 per pair). Every input and output
retains its original 3 by 3 canvas, colors, positions, and zero cells. Each
object is one nonzero input cell, a single 1 by 1 point of its own color,
listed in reading order; no two points of a pair share a column, so their bars
never overlap. Each output extends every point downward into a vertical bar of
its color, from the point's row to the bottom row of the canvas, so each bar is
1 to 3 cells tall and a point on the bottom row stays a single cell. The class
takes the standard entries `x`, `y`, `width`, `height`, `orientation`, and
`volume`, where `width` and `height` are the column and row counts of the
object's box and `volume` the number of its nonzero cells, each 1, and `color`
as its only descriptive scalar, with no canvas size. Like every class, it takes `grid` first and then `kind` as an
optional parameter, here with the default `default`, which names no geometry,
but every implementation passes its object's kind, `kind=l7544` for the
eleven points, as in
`o7ed0b8b9b5eb is Object(grid=[[6]], kind=l7544, x=2, y=0, width=1, height=1, orientation=0, volume=1, color=6)`,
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
canvas padded with `0` outside the bar. The `output_x`/`output_y` fields
record the bar's nonzero bounding-box origin, equal to
`output_value.x`/`output_value.y`, and
`output_value.width`/`output_value.height` equal the bar's size.
`output_canvas` is `EXACT` because each output keeps its input's canvas,
including the empty right column of the third training output. Orientation is
0 in both states because the points are symmetric and the bars are vertical.
The test pair follows the training pairs at the same level and is annotated by
the same rules.

The declarations open with the validation rule
`if $Object.grid is not [[$Object.color]]:`, which holds every point to a
single cell of its color: its grid must be the one-row, one-column list
`[[color]]`, and `is not` compares the two lists by their contents. The rule
below extends a 1 by 1 point down to the bottom row as a column one cell wide.
A larger object, or a point whose `color` names another color, runs the body,
`throw 'Object grid {{$Object.grid}} is not one cell of color {{$Object.color}}'`,
and stops the run. No rule changes `color`, so the condition reads it live.
Every point of the dataset is one cell of its color, so the rule throws for
none of them, and every snapshot is unchanged.

`dataset.d631b094.json` annotates the four original training pairs from
`data\training\d631b094.json`, in order, followed by its test pair, five
region instances in total, one per pair. Every input retains its original
3 by 3 canvas, colors, positions, and zero cells. Each input holds a single
nonzero color, and all cells of that color form one region, whether or not
they touch: 2, 3, 1, 4, and 5 cells per pair. Each output is a horizontal bar
of the region's color, one row high and as wide as the region's cell count,
giving the original 1 by 2, 1 by 3, 1 by 1, 1 by 4, and 1 by 5 outputs. The
class takes the standard entries `x`, `y`, `width`, `height`, `orientation`,
and `volume`, where `width` and `height` are the column and row counts of the
region's bounding box, 1 to 3 each, and `volume` the region's number of cells,
followed by `color` as a scalar. Like every
class, it takes `grid` first and then `kind` as an optional parameter, here
with the default `default`, which names no geometry, but every implementation
passes its region's kind, `kind=l9100` for each region, as in
`oe6495176f8fb is Object(grid=[[1, 0], [0, 1]], kind=l9100, x=0, y=1, width=2, height=2, orientation=135, volume=2, color=1)`,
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
input canvas; output masks retain each pair's full-size output canvas. The
`output_x`/`output_y` fields record the bar's nonzero bounding-box origin,
equal to `output_value.x`/`output_value.y`, and
`output_value.width`/`output_value.height` equal the bar's size.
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

The declarations open with the validation rule
`if any cell in $Object.grid.flat(): cell not in [0, $Object.color]:`, which
holds every region to its own color: each cell of its grid is `0`, a cell of
its box that the region does not cover, or its `color`. The rules below lay the
region's cells out as a bar of its `color`, so every cell must be that color. A
region whose grid holds another color, because it merges two objects or its
`color` names the wrong one, runs the body,
`throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color}}'`,
and stops the run. No rule changes `color`, so the condition reads it live.
Every region of the dataset holds only its own color, so the rule throws for
none of them, and every snapshot is unchanged.

`dataset.dae9d2b5.json` annotates the five exact original training pairs from
`data\training\dae9d2b5.json`, in order, followed by its two test pairs at the
same level, in the single canonical `src\dataset\dataset.dae9d2b5.json`,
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
only the standard entries `x`, `y`, `width`, `height`, `orientation`, and
`volume`, the number of the figure's cells, and `kind`, with
no color, panel index, cell list, or canvas-size parameter. Like every class,
it takes `grid` first and then `kind` as an optional parameter, here with the
default `default`, which names no geometry, but every implementation passes
its figure's kind as a bare word, `kind=l9100` for every figure, so no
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
snapshots start with the pair's input `canvas_width` and `canvas_height`;
input states
run the class alone, and output states run both implementations together with
all declarations, followed by `Object[:]`. The kind `l9100` is a single shape,
as in `dataset.28bf18c6.json`, in both states. A kind that no rule names, such
as the default `default` of an implementation that leaves out `kind`, or an
invented one, is left alone; the default applies to no pair.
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
when it lies within a panel. A wider figure runs the body,
`throw 'Object grid {{$Object.grid}} is wider than half of the canvas'`, and
stops the run. No rule changes `width`, so the condition reads it live. Every
figure of the dataset is 2 or 3 cells wide on its 6-column canvas, so the rule
throws for none of them, and every snapshot is unchanged.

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
before the test pair was read. The class takes only the standard entries `x`,
`y`, `width`, `height`, `orientation`, and `volume`, in that order, where
`width` and `height` are the column and row counts of the bar's box, the
nonzero bounding box of its input mask, and `volume` the number of its nonzero
cells, 6, 1, and 6 for every bar, followed by `kind`. It takes no descriptive
property, with no color, parts list, or canvas size, because the rules need
none: the bar's color travels in its masks, and its share of
the checkerboard follows from its row. Like every class, it takes `grid` first and then `kind`
as an optional parameter, here with the default `default`,
which names no geometry, but every implementation passes its object's kind as
a bare word, so no instance takes the default. Each implementation passes
its bar's `grid` first, `kind=l3058` second, and `width=6, height=1` right
after `y`, such as
`grid=[[9, 9, 9, 9, 9, 9]], kind=l3058, x=0, y=1, width=6, height=1, orientation=90, volume=6` for the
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

The declarations open with the validation rule
`if any cell in $Object.grid.flat(): any other in $Object.grid.flat(): cell is not 0 and other is not 0 and cell is not other:`,
which holds every bar to one color: the class has no color to compare with, so
two nested quantifiers of [NUC 62](../docs/nuc-0062.md) ask whether two of its
nonzero cells differ. Each bar becomes one color of the checkerboard, so it
must hold one color. A bar whose grid holds two colors runs the body,
`throw 'Object grid {{$Object.grid}} contains more than one color'`, and stops
the run. Every bar of the dataset is one color, so the rule throws for none of
them, and every snapshot is unchanged.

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
same rules would turn each separate piece as well. The class takes only the
standard entries `x`, `y`, `width`, `height`, `orientation`, and `volume`, in
that order, and `kind`, with no color, parts list, canvas size, or matrix of
cells: the
pattern's cells travel in its masks, its turn is its orientation, and the
rules read the canvas's width from the solver's `canvas_width`. `width` and
`height` are the column and row counts of the pattern's box, the nonzero
bounding box of its input mask, 3 and 3 for every training pattern and 3 and
2 for the test pattern, and `volume` is the number of the pattern's cells; each
implementation passes `width` and `height` right after `y`,
such as `width=3, height=3` for the first training input. Like every class, it
takes `grid` first and then `kind` as an optional parameter, here with the
default `default`, which names no geometry, but every implementation passes its
pattern's kind as a bare word, `kind=l9100` for each pattern, so no
instance takes the default. Every training
pattern's box spans its canvas, 3 by 3 from the origin, 0 and 0, before and
after the turn, so the training pairs alone also fit turning the pattern in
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

The declarations open with the validation rule
`if $Object.grid.length is not $Object.height or any row in $Object.grid: row.length is not $Object.width:`,
which holds every pattern's grid to its box: `height` rows of `width` cells
each. The rules below turn the pattern a quarter turn and move its box across
the canvas. A grid of another size, cropped wrongly or from another object,
runs the body,
`throw 'Object grid {{$Object.grid}} does not have {{$Object.height}} rows of {{$Object.width}} cells'`,
and stops the run. No rule changes `width` or `height`, so the condition reads
them live. Every pattern of the dataset fills its box, so the rule throws for
none of them, and every snapshot is unchanged.

`dataset.fafffa47.json` annotates the five exact original training pairs from
`data\training\fafffa47.json`, in order, followed by its test pair at the same
level, in the single canonical `src\dataset\dataset.fafffa47.json`, twelve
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
panels are open. The class takes the standard entries `x`, `y`, `width`,
`height`, `orientation`, and `volume` first, in that order, where `width` and
`height` are the column and row counts of the figure's box, the nonzero
bounding box of its input mask, and `volume` the number of its nonzero cells,
then `kind`, and then `holes`, the `[column, row]` cells of its panel that
the figure leaves empty, counted from the panel's top-left corner in reading
order, as a list, such as `[[0, 0], [0, 1]]` for the top figure of the first
training input. It takes no color, cell list, panel index, or canvas size.
The figure boxes are 3 by 3, rows by columns, except the
bottom figures of the third and fifth training pairs, 2 by 3 at `y` 4, and the
top figure of the fifth, 3 by 2 at `x` 1; each implementation passes `width`
and `height` right after `y`. Like every class, it takes `grid` first and then `kind` as an
optional parameter, here with the default `default`, which names
no geometry, but every implementation passes its figure's kind as a bare word,
`kind=l9100` for each figure, so no instance takes the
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
`canvas_height`; input states run the class alone, and output states run both
implementations together with all declarations, followed by `Object[:]`. Kinds
identify the geometry: `l9100` is a single shape, as in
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
and their kinds as bare words, with no quoted string but the validation
message, and the implementations pass bare kinds, so the class default
`'default'` and the message of the validation rule below are the dataset's only
quotes. The test pair follows the training pairs at the same level and is
annotated by the same rules.

The declarations open with the validation rule
`if any cell in $Object.grid.flat(): any other in $Object.grid.flat(): cell is not 0 and other is not 0 and cell is not other:`,
which holds every panel figure to one color: the class has no color to compare
with, so two nested quantifiers of [NUC 62](../docs/nuc-0062.md) ask whether
two of its nonzero cells differ. Each panel holds one figure of one color,
whose empty cells the rules compare. A panel figure whose grid holds two colors
runs the body,
`throw 'Object grid {{$Object.grid}} contains more than one color'`, and stops
the run. Every panel figure of the dataset is one color, so the rule throws for
none of them, and every snapshot is unchanged.

## ARC proposal agent

Run `/arc-purposal [<puzzle-id>] [--strategy-policy <absolute-json-path>]`
to take one training puzzle through the
[arc-purposal](../.claude/agents/arc-purposal.agent.md) workflow in its
[skill](../.claude/skills/arc-purposal/SKILL.md):

1. The [arc-dataset](../.claude/agents/arc-dataset.agent.md) agent writes the
   puzzle's instruction dataset, using any dataset in `src\dataset` as a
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
3. `bun start <puzzle-id>` runs once, with that candidate's runtime when there
   is one, while the workflow waits up to 30 minutes for it. Exit status `0` is
   an exact match; a run still going at 30 minutes is killed and does not pass.
4. The requested NUC follows the automatic acceptance rule. A compile error, a
   failing test or a backward-compatibility break rejects it. Otherwise an
   exact match or an evaluator acceptance makes it Accepted, and any other
   result makes it Automatic-Accepted, with the policy results recorded in the
   NUC.
5. Whenever a quote is used in `src\dataset`, the workflow triggers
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
6. The workflow itself never changes the solver, neither its TypeScript nor its
   agent in `agent/`. Before the run, it makes the puzzle the default
   `puzzle_id` in `arc.config.json`. When the dataset, the candidate, or the run shows that the solver needs a
   change, the final report suggests it for review.
7. The workflow then creates or updates the puzzle's progress record,
   `docs\ARC-NUC-<puzzle_id>.md`, in the format of the existing records such as
   [ARC-NUC-0ca9ddb6](docs/ARC-NUC-0ca9ddb6.md): a gestalt overview of the
   puzzle zoomed out to its figures, their relations, and its whole change,
   the dataset, any NUC and its outcome, every run's exit status and
   difference, and the open items. Every invocation brings the gestalt
   overview up to date, and the record keeps earlier runs.
8. Finally, the workflow commits its own changes in one commit and pushes it:
   the dataset, its README paragraph, the regenerated `dataset.pdf`, its
   reporting-list entry, the default `puzzle_id`, and the progress record, as
   far as it changed and kept them, never another session's changes. A
   requested NUC's outcome has its own
   `NUC <number> <Title>` commit, pushed when the outcome is decided.

Without a puzzle ID, the workflow chooses one from `data\training`. It skips
the [genesis puzzle](#instruction-datasets) and every puzzle that already has a
`dataset.<puzzle_id>.json`, then takes the puzzle whose largest training
matrix has the fewest cells, breaking ties by the fewest total training cells
and then by the lowest ID. Only training pairs are measured.

Every requested NUC requires a retained strategy-policy checkpoint, or an
explicit `--strategy-policy <absolute-json-path>` outside the repository.
For an initial trial, supply the empty-history policy from the
[existing NUC bandit contract](../CONTRIBUTING.md#reward-driven-proposal-strategies).
There is no automatic initialization/reset; missing or invalid state pauses
before drafting or a solver run. A dataset-only invocation needs no policy.
Selection happens before drafting, and the independent evaluator updates
from verified NUC usefulness/cost evidence before the ARC run. The session
learning result retains the latest checkpoint for the next authorized NUC;
unscored trials keep the prior head. ARC answers, scores and acceptance never
train this learner, which does not train LLM weights or authorize extra runs.

Append `--hint <text>` to suggest the puzzle's objects, their roles, or its
transformation, placing `--strategy-policy` before it when supplied. Only the
arc-dataset agent receives the hint, and it keeps only what the training pairs
confirm.

The run makes paid OpenRouter calls and shows the expected test grid, so it
runs once, is never repeated to obtain a pass, and its output never feeds back
into the dataset or the candidate. The
[ARC instructions](../.claude/rules/arc.instructions.md) require an
object-oriented Nucleoid world model, training-only rule inference, and
exact-grid evaluation without test-answer leakage.

ARC LLM exchanges follow **JSON data in, JSON data out**, with the exceptions
that [What the model reads](#what-the-model-reads) lists. Every tool call and
every answer is one complete JSON document, and executable Nucleoid code
travels in explicit JSON string fields. Arguments are validated before symbolic
execution or composition.

## ARC Benchmark

The ARC benchmark provides a dataset and evaluation benchmark designed to test the reasoning abilities of AI models. The Abstraction and Reasoning Corpus (ARC) benchmark, introduced by François Chollet, tests an AI's ability to demonstrate general intelligence rather than task-specific performance. Unlike traditional benchmarks that focus on training models on large, fixed datasets, ARC assesses how well an AI system can generalize, reason abstractly, and solve novel problems using limited information—skills akin to human cognitive abilities. It challenges AI to learn and adapt without task-specific training, emphasizing flexibility and the capacity to understand and apply abstract relationships. Designed with problems that a human can solve using common sense and basic reasoning, ARC remains difficult for AI, highlighting the gap between current models and true human-like cognitive capabilities. This benchmark is seen as a significant step toward developing Artificial General Intelligence (AGI), as it requires AI systems to exhibit foundational skills like inductive reasoning, analogy-making, and adaptability, pushing AI research toward more human-like problem-solving abilities.

https://arcprize.org

![ARC Puzzle Example](https://github.com/user-attachments/assets/41701a8e-5639-4f35-96ae-f4815dbd59cc)

## Nucleoid Approach

Nucleoid aka `nuc` approaches Neuro-Symbolic AI with introducing an intermediate language. Briefly, Nucleoid is a declarative, logic-based, contextual runtime that tracks each statement in declarative syntax and dynamically creates relationships between both logic and data statements in the knowledge graph to used in decision-making and problem-solving process.

> **Essential intelligence** is integration of pattern, data and logic.

This concept is also introduced in _Thinking, Fast and Slow_ by Daniel Kahneman, where System 1 operates through pattern recognition, while System 2 applies logical reasoning. Data acts as the bridge, enabling collaboration between these systems to yield insights based on both probabilistic and deterministic information. However, the real challenge lies in enabling effective collaboration between the two systems so they can understand and support one another.

We've found that using an intermediate, ubiquitous language is highly effective beyond NLP and CoT methods, as it allows both pattern recognition and logical reasoning to be represented through 5GL, facilitating seamless bidirectional communication between the systems.

## Benchmark

![Benchmark](https://github.com/user-attachments/assets/e9d30330-6d4f-461b-9b9e-c8d1b9eccaf5)

This benchmark demonstrates how LLMs respond to different prompting methods for ARC subtasks. Our observations indicate that using natural language prompts often yields inconsistent and unpredictable results, particularly in chain-of-thought (CoT) reasoning. However, switching to 5GL such as `nuc` lang, significantly increases accuracy, with LLM responses approaching deterministic behavior. Notably, `nuc` lang achieves this performance without extensive training requirements. This suggests that structured, high-level programming languages may be more effective for certain types of task prompting in LLMs compared to conventional natural language approaches.

---

**Nucleoid**

![3aa6fb7a_nuc](https://github.com/user-attachments/assets/98c5147e-d1b9-4a09-8c38-0c803d99ea55)

**ChatGPT o-1**

![3aa6fb7a_chatgpt-o1](https://github.com/user-attachments/assets/84febfe8-4c6d-4390-91f0-0bdca35edab0)
