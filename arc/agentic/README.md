# ARC agentic: agent-directed solver

In the [ARC workspace](../README.md), the reference solver [static](../static/)
runs a fixed pipeline: the program decides which step comes next and asks a
model for one answer at a time. In `agentic` a coding agent chooses the steps,
run by [OpenCode](https://opencode.ai), the default, by [Pi](https://pi.dev) or
by [Qwen Code](https://github.com/QwenLM/qwen-code):

- **Search.** Before the agent starts, a decision model finds the solved
  puzzles that are most like this one. The terminal lists them, and the agent
  begins with them.
- **Generalize.** The agent states a world model: the Nucleoid class `Object`
  and declarative rules over `$Object`.
- **Figure out instances.** It names the objects of every training pair and
  of the test input, each with the statement that constructs it.
- **Apply.** Nucleoid runs the rules over those objects. The agent draws the
  test objects as their output states describe them, and the program
  composes the prediction.

Between learning and predicting, the agent also **synthesizes**: the
workbench moves and turns the objects of a training pair, and the agent
applies its world model to those copies as it will to the test input. At
least one such pair has to pass.

After [the search](#the-search), the program itself calls no model. It offers a **workbench**: eleven tools
that hold the puzzle, run Nucleoid, measure, check, synthesize and compose.
The agent decides which tool to use next, reads what does not agree with the
puzzle yet, and goes back as far as it needs to. The workbench keeps
[the loop](#the-loop): the order of the steps, and how often each may fail.

```
 arc.ts ─► flow ─► search ─► decision model
             │
             ├───► conductor ─► coding agent ─► model
             │                        │
             │                  tool calls (JSON)
             │                        ▼
             └── milestones ◄──── workbench ─► Nucleoid
                 log, score
```

## Run

A run needs Node 24.11.1 or newer and an OpenRouter key. The workspace
includes the SDKs of OpenCode, Pi and Qwen Code, so none of these programs has
to be installed.
**Solving a puzzle calls paid models**: a decision model twice, then a language
model as many times as the agent takes steps. From the repository root:

```sh
cargo build
cd arc
bun --no-env-file install --frozen-lockfile
bun --no-env-file run agentic 25ff71a9
```

`agentic` is the default solver of the workspace, so `bun start` in `arc/` runs
it too. Both commands take the same arguments as the local `start` script in
`arc/agentic/`. With `--conductor pi` or `--conductor qwen-code`, another
harness runs the agent; `conductor.use` in `arc.config.json` holds
[the default](#conductors), `opencode`.

| Command in `arc/agentic/`                           | What it does                                          |
| --------------------------------------------------- | ----------------------------------------------------- |
| `bun --no-env-file run start [puzzle_id] [options]` | Solves one puzzle; without an ID, the configured one  |
| `bun --no-env-file run start --print-config`        | Prints the resolved configuration and exits           |
| `bun --no-env-file run start --print-tools`         | Prints the tools as the agent is told them, and exits |
| `bun --no-env-file run typecheck`                   | Runs `tsc --noEmit`                                   |
| `bun --no-env-file run lint`                        | Checks with ESLint and Prettier                       |
| `bun --no-env-file run format`                      | Formats with Prettier                                 |

| Option                          | Meaning                                                                                                 |
| ------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `--config <file>`               | Another configuration file than `arc.config.json`                                                       |
| `--puzzles <directory>`         | Another puzzle folder than `paths.puzzles`, such as `../data/evaluation`; it starts from `arc/agentic/` |
| `--conductor <name>`            | Another harness: `opencode`, `pi` or `qwen-code`                                                        |
| `--model <provider/name>`       | Another model, as the harness's file in `agent/` names it                                               |
| `--agent <name>`                | Another agent file from `agent/agents/`                                                                 |
| `--reasoning`, `--no-reasoning` | With the model's own [reasoning](#reasoning) or without it, whatever the configuration says             |
| `--loop`, `--no-loop`           | With [the loop](#the-loop) or [without it](#without-the-loop), whatever the configuration says          |
| `--only-puzzle-dataset`         | Offers the genesis examples and the puzzle's own, not all of them                                       |

The solver exits with the number of cells in which the result differs from
the expected output, at most 255, so `0` is an exact match. Both grids are
first [cropped](../README.md#9-compare-the-result) to their nonzero cells,
because the composed [canvas](#limits) cannot always give an output its blank
edges. A run that fails prints a failure box and exits with `1`: the agent
never submitted, ran out of time, or its model could not be reached.

### Environment

| Variable              | Meaning                                                          |
| --------------------- | ---------------------------------------------------------------- |
| `OPENROUTER_API_KEY`  | The key that the search and the harness send to OpenRouter       |
| `NUCLEOID_EXECUTABLE` | The Nucleoid executable, instead of the configured one           |
| `DOTENV_CONFIG_PATH`  | The one environment file to read, instead of the configured ones |

Process variables take precedence. By default `agentic` reads only the shared
`arc/.env` (`../.env` from `arc/agentic/`). `--no-env-file` disables Bun's
automatic loading. A custom `paths.env` lists files in the order to read
them; `DOTENV_CONFIG_PATH` replaces that list.

### Shared data

Relative to `arc/agentic/`, the defaults are `../data/training` for puzzles,
`../dataset` for instruction datasets, `../arc.ebnf` for their grammar and
`../../target/debug/nucleoid` for the executable. `--puzzles <directory>` reads
the puzzle of one run from another folder: with `--puzzles ../data/evaluation`,
a puzzle of the evaluation set runs without a copy of its file beside the
training puzzles. The agent configuration
(`agent/`), the harnesses' homes (`.<conductor>-home/`) and run logs
(`logs/<puzzle_id>.log.json`) stay in `arc/agentic/`. So does the solver's own
code: it imports nothing from another solver's directory. The package
[`decision-search`](../decision-search/README.md), which it depends on, stands
beside it in the workspace.

## How a run goes

1. The CLI starts a [run log](../README.md#run-logs-and-retries), and
   `flow.ts` loads the puzzle.
2. [The search](#the-search) finds the datasets that are most like the puzzle.
   The terminal lists them in its first section, **Search**.
3. `flow.ts` opens a workbench with the training pairs, the test input and the
   datasets found. The expected test output stays in the flow.
4. The workbench is served on `127.0.0.1`, on a port the system picks, to
   requests that carry the run's random token.
5. The conductor starts the agent and gives it the task as one JSON document:
   `{"operation":"solve","puzzle_id":"25ff71a9"}`.
6. The agent calls tools. The terminal shows each call as it is carried out,
   and opens a new section each time the agent turns to another kind of work:
   **Study**, **Learn** or **Predict**, numbered as they come. With
   [reasoning](#reasoning), it also shows what the model thinks between its
   calls, step by step.
7. When the agent stops without a prediction, it gets one more message:
   `{"operation":"continue","reason":"prediction_not_submitted","status":{…}}`.
   When it goes [round in circles](#circles), it starts over instead.
8. `submit` freezes the prediction, and the run ends there: the conductor
   waits no longer for the agent, and a harness ends the agent's turn. Only
   then does the flow read the expected output, crop it and the result to
   their nonzero cells, compare the two, and finish the log with
   `outcome.difference`. The log keeps both grids whole.

`src/reporting/journal.ts` checkpoints `current_call` before dispatch and
adds answered calls to `calls`, including refusals. It writes through
`src/reporting/run-log.ts`, which archives the previous log and replaces the
file at each checkpoint. `events` retains the
agent's reported activity, without the text of its [reasoning](#reasoning),
and intermediate objects, states and synthesized copies, even when a later
object fails or the agent replaces a model.
`train`, `synthesized` and `test_instances` show the latest workbench state.
A failed run records `outcome.error` and the exception instead of a score.

### The search

Which solved puzzles help with this one is a question of what happens to the
objects, and no word in the datasets says it. So a decision model compares the
grids. Such a model answers questions with probabilities instead of text.
`src/data/search.ts` asks it twice, through the package
[`decision-search`](../decision-search/README.md):

1. **Yes or no, for every dataset:** is it relevant to the puzzle? One request
   carries the puzzle's training pairs, the pairs of all datasets that
   `few_shot.scope` offers, and one question for each dataset. The answers are
   the `relevance`. The search finds every dataset that reaches
   `few_shot.search.relevance`, 50 % by default.
2. **One choice among those found:** which is the closest? The shares that the
   model gives them, `closest`, add up to 100 % and set the order. With fewer
   than two there is nothing to choose, and no second request.

The terminal lists all of them, here for `ecdecbb3`, which has no dataset of its
own:

```
┌──────────────────────────────────────┐
│ 1.2 Related datasets                 │
├────────┬───────┬─────────┬───────────┤
│dataset │closest│relevance│changes    │
├────────┼───────┼─────────┼───────────┤
│23581191│45%    │76%      │grown 6    │
│67a423a3│29%    │87%      │grown 4    │
│bdad9b1f│15%    │90%      │grown 6    │
│b8cdaf2b│5%     │68%      │grown 5    │
│ba26e723│5%     │50%      │recolored 6│
│line    │1%     │56%      │grown 10   │
│db3e9e38│0%     │54%      │grown 3    │
└────────┴───────┴─────────┴───────────┘
```

- **How many it finds** differs from puzzle to puzzle, and a little from run to
  run, because equal requests get slightly different answers. When no dataset
  reaches the `relevance`, the terminal shows `(empty)` and the run goes on.
- **To limit the number,** set `few_shot.search.results`. With `5`, the list ends
  after the first five, chosen among the ten most relevant.
- **The agent** gets the same datasets at the top of its [examples](#examples),
  marked with their rank. The others stay on the list below them, so a wrong
  find hides nothing.
- **What the model sees** is JSON with grids alone: no rules, no names, and not
  the test input. The puzzle's own dataset is searched like the others, and
  where there is one, it comes first.
- **When it fails,** without a key or after 30 seconds, the terminal says why
  and the run goes on without it.
- **The log** keeps the settings, the datasets it searched, those it found, and
  the usage under `search`.
- **To leave it out,** set `few_shot.search` to `null`.

The `relevance` says how much the grids look alike, not that a dataset helps. Of
the datasets found for [31 puzzles](#verification) and judged by hand, about four
in ten were related. Their median `relevance` was 62 %, that of the others 56 %.

## The workbench

Every tool takes JSON and answers with one JSON document. The agent knows the
tools as `arc_<tool>`, and in Qwen Code as `mcp__arc__<tool>`.

| Tool         | Arguments                                                                                              | What it does                                                                                                                           |
| ------------ | ------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------- |
| `puzzle`     | none                                                                                                   | The training pairs and the test input                                                                                                  |
| `examples`   | `id?`, `view?` (`model` or `full`)                                                                     | Lists the solved examples and what becomes of their objects, or returns one: its world model, or all of it                             |
| `grammar`    | none                                                                                                   | The grammar of the Nucleoid code that the examples use                                                                                 |
| `components` | `scope`, `pair?`, `side?`, `connectivity?`, `same_color?`, `gap?`                                      | Separates a grid into connected components and measures each                                                                           |
| `define`     | `class_declaration`, `declarations`, `output_canvas`                                                   | Sets the world model, checked by a Nucleoid run without objects                                                                        |
| `instances`  | `scope`, `pair?`, `instances[]` (`input_instance_matrix`, `output_instance_matrix?`, `implementation`) | Sets the objects of one training pair or of the test input                                                                             |
| `execute`    | `scope`, `pair?`                                                                                       | Runs the rules over the objects and returns their output states                                                                        |
| `synthesize` | `pair`, `variation?`, `implementations[]?`                                                             | Makes a variation of one training pair, a moved and turned copy of each object; with `implementations`, runs the rules over the copies |
| `render`     | `instance_name`, `output_instance_matrix`, `pair?`, `variation?`                                       | Takes the agent's drawing of one test object or of one synthesized copy, crops it and places it at the output state's `x` and `y`      |
| `submit`     | `override?`                                                                                            | Composes the prediction from the drawings and freezes it                                                                               |
| `status`     | none                                                                                                   | What is done, what remains and every open check                                                                                        |

An accepted call answers `{"ok": true, …}`. Where it applies, the answer lists
`checks`, what does not agree with the puzzle yet, and `remaining`, the
operations that come next in [the loop](#the-loop). Nothing waits for an
operation marked `optional`.

A refused call answers `{"ok": false, "error": …, "issues": [{"code", "path",
"expected"?, "actual"?}]}` and leaves the world model and the objects as they
were, unless it ends [the loop](#the-loop). When Nucleoid is what failed, the
answer also carries its `diagnostic` and the `program` it ran, so the line and
column of the diagnostic can be read. A refusal that comes from the loop or uses
up a try carries `remaining` too.

### Examples

The agent picks its few-shot examples itself. `examples` lists every
instruction dataset that `few_shot.scope` offers. Those that
[the search](#the-search) found stand first, and `related` is their rank. The
`changes` of an entry count what becomes of its objects between the input and
the output, over all its pairs. One entry, shortened:

```json
{
  "id": "dae9d2b5",
  "related": 1,
  "changes": { "moved": 7, "recolored": 14 },
  "pairs": 7
}
```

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
to use the list: begin with the ones that the search found, and go on to the
others when their world models do not fit; choose several related examples, not
only the closest one, read their world models, read the closest ones in full,
and come back for more whenever a rule, a refused call or an open check calls
for it.

#### Kind names

The dataset files name each kind of object by a code, `l` and four digits,
such as `l9100`. The agent does not get these codes. When a run first reads
the datasets, `src/data/kinds.ts` draws a random name of the same form for
every kind of every dataset. The name replaces the code everywhere in that
dataset: in the rules, the implementations and the states. So the kind of
`746b3537` was `l9223` in one run, and it has another name in the next.

- **Within a run** the names stay, so an example that is read twice names its
  kinds alike. No two datasets share a name, not even where their files use
  the same code.
- **`unknown` and `default`** are words, not codes, and stay as they are.
- **The files** keep their codes. The run log holds every answer with the
  names of its run.

### The loop

The work goes through four steps, the same with every harness: the training
pairs, a synthesized pair, the test input and the submission. The workbench
keeps their order and counts what fails. A step that is not open yet is refused
as `incomplete`, and its issues name what is missing.

| Step               | It is done when                                                | When it fails                                                                                   |
| ------------------ | -------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| Training pairs     | the rules give every object the state its output cells measure | Up to 3 different sets of instances for the failed pair, then a different declaration           |
| A synthesized pair | [at least one](#synthesis) passes                              | The pair is skipped and never tried again, and another training pair's variation takes its turn |
| The test input     | every object has a state and its drawing                       | Up to 3 different sets of instances, then a different declaration                               |

- **What a failure is.** A training pair and the test input fail when Nucleoid
  refuses their objects or their run: `nucleoid_error`,
  `invalid_object_state`, `invalid_object_states`. A training pair also fails
  when an output state is not what the object's output cells measure
  (`state_mismatch`). A matrix that does not fit its grid, or a statement that
  does not measure its cells, is refused before the rules run and uses up no
  try. The open checks that no run decides, such as `output_mismatch`, use up
  none either and hold up no step but the submission.
- **Instances first.** Under each declaration, every training pair and the test
  input take `workbench.retries` different sets of instances after the first one
  that failed. `remaining` says which pairs need them, how many are left and
  what follows:

  ```json
  {
    "operation": "instances",
    "scope": "train",
    "pairs": [1],
    "reason": "failed",
    "tries_left": 2,
    "afterwards": "define"
  }
  ```

  As long as every failed grid has a set left, `define` is refused as
  `instances_first`, and its issues give the `tries_left` of each failed grid.
  The declaration has not run then, so it can come again.

- **Then a different declaration.** Once a failed grid has no set left, the
  entry is `define` with the reason `tries_used_up`, and more instances for that
  grid are refused. In training, `declarations_left` says how many different
  declarations are left. The class and the rules make a declaration; their
  comments and the `output_canvas` do not. A different one keeps the instances
  and gives every grid its tries again. The training pairs and a synthesized
  pair then have to pass under it before the test input opens again.
- **Repeats.** What has failed is refused when it comes again, as
  `already_failed`: the same instances, a run that has nothing new to run, or a
  declaration that failed with the present instances. A refused repeat uses up a
  try, and a `define` that comes too early uses up a set of every failed grid.
  The one that uses up the last set is taken, unless its declaration has failed
  already: then it is refused and counts as one of the declarations. So an agent
  that insists still comes to the end of the loop. The present declaration, sent
  again before it has failed, is taken and does not count.
- **The end.** From the first failure in training on, `workbench.retries` also
  counts the different declarations. When the last one has failed too, the
  workbench takes back the declaration that came closest, the one with the
  fewest `state_mismatch`, together with its instances and their states. The
  answer carries it as `kept`, its checks stay open, and the work goes on with a
  synthesized pair. In training, only the `output_canvas` can still change; any
  other `define` is refused as `declarations_used_up`. The submission needs
  `override: true`. A right model can end like this: the rules of `017c7c7b`
  leave `volume` as it was, and the training cells contradict that. A
  declaration under which Nucleoid refuses a pair cannot be taken back, so the
  loop goes on as long as there is no other.
- **The test input** has no expected states to come close to, so nothing is
  taken back there. A different declaration after its last set starts again with
  the training pairs, with tries and declarations counted anew.

As long as nothing fails, the loop asks for nothing but the synthesized pair, and
the agent chooses its steps. With `"instances_first": false` in `workbench`, it
may also define a different declaration while sets are left; the entry then
carries `"or": "define"`.

`src/workbench/loop.ts` keeps the order, the tries and the end, and
`src/workbench/attempts.ts` what has failed under each declaration.

#### Without the loop

`--no-loop` for one run, or `"loop": false` in `workbench`, leaves the loop out,
with every harness. The [ARC Benchmark](../README.md#github-actions-reporting)
workflow offers the same choice. The solver then works as it did before it had
the loop:

- **No order.** A call needs only what it works on, so the rules can run over the
  test input at any time. Only the submission waits: for the states of every
  grid and the drawings of the test objects.
- **No tries.** What has failed can come again, and any declaration that
  Nucleoid takes replaces the one before it. The workbench never goes back to an
  earlier one, and a refused call changes nothing.
- **Synthesis is optional.** No pair has to pass and none is skipped. Statements
  that were refused can be sent again, and a copy can be drawn again.
- **Other instructions.** The agent reads `solver-without-loop.md` instead of
  `solver.md`, unless `--agent` or the configuration names a file. The run's
  header and its log name the one it read.

`retries`, `instances_first` and `synthesis.minimum` then have no effect. The
[checks](#checks), the gate of the submission and
[starting over](#circles) stay the same.

### Checks

A **hard check** refuses the call. An **open check** lets the call through and
stays listed until it is resolved.

| Check                                                                                                    | Code                                        | Kind |
| -------------------------------------------------------------------------------------------------------- | ------------------------------------------- | ---- |
| An instance matrix has its grid's size                                                                   | `shape_mismatch`                            | hard |
| Every nonzero cell of an input instance is the grid's cell                                               | `cell_mismatch`                             | hard |
| Every nonzero cell of an output instance is the output's cell, unless a later object covers it           | `cell_mismatch`                             | hard |
| An input instance has at least one cell                                                                  | `empty_instance`                            | hard |
| Each implementation constructs an object, under a name of its own                                        | `nucleoid_error`, `duplicate_instance_name` | hard |
| The `x`, `y`, `width`, `height` and `volume` an implementation gives are what the object's cells measure | `state_mismatch`                            | hard |
| A `color` that an implementation gives as a number is the one color of the object's cells                | `state_mismatch`                            | hard |
| The rules give every object a state, and no other object                                                 | `no_object`, `unknown_object`               | hard |
| The rules put every test object that is drawn at a whole column and row, from 0 to 1000                  | `not_integer`, `out_of_range`               | hard |
| Every nonzero cell of an input belongs to an object                                                      | `uncovered_cells`                           | open |
| A training pair's output objects compose to the pair's output, blank edges aside                         | `output_mismatch`                           | open |
| A training object's output state is what its output cells measure                                        | `state_mismatch`                            | open |
| A training object's `orientation` turns as its cells do, where they show a turn                          | `state_mismatch`                            | open |
| A training object has a `kind` under which the rules give the state its output cells measure             | `kind_mismatch`                             | open |
| Some `kind` lets the rules give a training object the state its output cells measure                     | `rule_mismatch`                             | open |
| A test object's `kind` is one that a training object has, or `unknown`                                   | `unseen_kind`                               | open |
| A test object's drawing is what its output state describes                                               | `drawing_mismatch`                          | open |
| A test object's drawing shows the figure of its training twins, or the input figure that its state keeps | `drawing_mismatch`                          | open |

`cell_mismatch` ends its `path` with the cell's row and column, carries the
grid's color in `expected`, and lists at most 8 cells of an instance. On the
output side, the objects are compared in the order of the call: a later
object covers what earlier ones put under it, as in the composed output, so
a cell under a later object's cell may differ from the output's. An output
instance may be empty, for an object that leaves the output.

`output_mismatch` crops the composed output and the pair's output to their
nonzero cells, as the [score](../README.md#9-compare-the-result) does, and
counts the cells in which the crops differ. So it finds an output cell that no
object holds. It does not find a wrong `output_canvas`, which changes only blank
edges. `uncovered_cells` compares the whole input grid.

`state_mismatch` at `color` carries in `expected` the one color of the
object's cells, or the list of their colors when they have several. Only a
property named `color` that holds a number is compared.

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
without its drawing. So it is while a step of [the loop](#the-loop) is open.

#### Turns

A turn can leave an object's place, size and volume as they were. So
`state_mismatch` also compares how far a training object turns in its states,
from the input state's `orientation` to the output state's, with how far its
cells turn. The workbench crops the object's cells in both grids and turns the
input cells by 0, 90, 180 and 270 degrees, clockwise, as `orientation` counts.
When one or more of these turns give the output cells, colors included, the
change of `orientation`, modulo 360, must be one of them.

The finding points at the output state's `orientation`, with the `path`
`train`, the pair, `instances`, the object's index, `output_value`,
`orientation`. `expected` lists the orientations that the cells show, more
than one for a figure that a half or a quarter turn leaves as it is, and
`actual` is the one that the state gives. The other [kinds](#kinds) are tried
for such an object as for any other that disagrees.

The turn is not compared in three cases:

- **No turn fits.** The object changed in another way, such as its shape or
  its colors, and its `orientation` may have changed with it.
- **A mirror image fits too**, as for every figure that has a mirror axis. The
  cells then do not say whether the object was turned or mirrored.
- **There is nothing to compare.** The object has no cells in one of the
  grids, or no number as `orientation` in one of its states.

#### Figures

The datasets say a turn by `orientation` alone: `width` and `height` stay
those of the unturned figure. An object is a **kept figure** when its input
state and its output state hold the same numbers as `width`, `height` and
`volume`, the `volume` above `0`, and their `orientation`s differ by a
multiple of 90 degrees. That difference, modulo 360, is its **turn**. A state
without `orientation` counts as `0`. A kept figure is an **unchanged figure**
when its two states are equal in every property but `id`, `x`, `y` and
`orientation`.

For a training object that is a kept figure with a turn of 90 or 270,
`state_mismatch` reads `width` and `height` as stated or swapped, whichever
its output cells measure. When neither does, it reports them as stated.

A drawing is compared with the training objects as well as with its output
state. The **witnesses** are the training objects of the pairs whose rules
have run under the current world model, without a `state_mismatch` of their
own. **The turn rule holds** when at least one witness is a kept figure, and
the output outline of every such witness is its input outline turned
clockwise by its turn. While it holds, the drawing of a kept figure with a
turn of 90 or 270 is turned too: it must be as wide as the state's `height`
and as high as its `width`, which `drawing_mismatch` then carries in
`expected`. **The cells rule holds** when at least one witness is an
unchanged figure, and the output cells of every such witness are its input
cells turned clockwise by its turn, colors included.

The figure of a drawing is compared once, by the first row that applies:

| When                                                                         | The drawing must                                         | `path` ends with |
| ---------------------------------------------------------------------------- | -------------------------------------------------------- | ---------------- |
| The object has twins, and their output cells are the same                    | have those cells                                         | `crop`           |
| The turn rule and the cells rule hold, and the object is an unchanged figure | be its input figure, turned by its turn                  | `crop`           |
| The turn rule holds, and the object is a kept figure                         | have the outline of its input figure, turned by its turn | `outline`        |

A **twin** is a witness with the object's input cells, colors included, and
with the object's input state and output state in every property but `id`,
`x` and `y`. All these matrices are cropped to their cells. `expected` holds
what the drawing must be and `actual` what it is; at `outline` both are
matrices of `0` and `1`. The finding stands beside those of the drawing's
place, size and volume: its `path` is `test`, the object's name, and `crop`
or `outline`. An object that is not drawn, or that no row applies to, is
compared with its output state alone. The witnesses are those of the moment:
a training pair that waits for `execute` lends none.

Where the first row applies, the twins also decide how `width` and `height`
are read: the drawing must be as wide and as high as their output cells,
whatever the turn rule says, and `drawing_mismatch` carries that width and
height in `expected`. A drawing that has the twins' cells then opens no
`drawing_mismatch`.

[Synthesized copies](#synthesis) are compared in the same way.

#### Kinds

A rule that a kind guards, `if $Object.kind is l6747:`, skips an object that
was given another kind. `state_mismatch` then says that the object's output
state is wrong, but not whether its label or the rule is. So when `execute`
has run the rules over a training pair, the workbench runs the pair again for
each object whose output state disagrees, with that object under each other
kind, and adds at most one finding for the object to the pair's checks:

| Code            | When                                                                    | `expected`                | `actual`                                         |
| --------------- | ----------------------------------------------------------------------- | ------------------------- | ------------------------------------------------ |
| `kind_mismatch` | At least one other kind explains the object                             | The kinds that explain it | The kind the object has                          |
| `rule_mismatch` | Kinds were tried, none explains it, and the pair has no `kind_mismatch` | none                      | `{"kinds": […]}`: the kinds tried, its own first |

`kind_mismatch` points at the object's `kind`, with the `path` `train`, the
pair, `instances`, the object's index, `input_value`, `kind`. `rule_mismatch`
points at its `output_value`. Both list the kinds in the order tried.

While an object of a pair has `kind_mismatch`, no object of that pair gets
`rule_mismatch`: another object may disagree only because of that wrong kind.
The rules run again once the kind is corrected, and the pair's findings are
then computed anew.

- **The kinds tried** are, besides the object's own and in this order, every
  kind that the rules compare `kind` with (`is`, `is not`, `==` or `!=`, then
  one word), every kind that a training object has in its input state,
  `unknown` and `default`. Only plain words are tried, and each is written
  into the program as a quoted string.
- **A relabelled run** states the canvas, the class, every implementation of
  the pair, `<instance_name>.kind = "<kind>"`, the rules and `Object[:]`. The
  kind is assigned before the rules are stated, so the rules meet the object
  under it. The pair's own run states the rules first, so the workbench runs
  the new order once without a relabel: when that gives other states than the
  pair's own run did, the pair gets neither finding.
- **A kind explains the object** when its run gives the object an output
  state that agrees with its cells in what `state_mismatch` compares, and no
  other object of the pair that agreed before disagrees now.
- **A run that Nucleoid refuses**, a rule that throws included, counts as not
  tried and never refuses the call. An object gets neither finding when its
  input state holds no `kind` as a string, or when no kind could be tried.
- **The bound** is the first 8 disagreeing objects of a pair and 8 kinds for
  each: at most 65 runs after the pair's own. The rules' kinds come first, so
  one of them is left out only when the rules name more than 8 kinds besides
  the object's own.
- **The findings belong to the pair's execution.** They stay with the pair's
  other checks, in `execute`, `status` and a refused `submit`, until the pair
  is executed again, its objects are replaced or the world model changes. New
  objects for another pair do not compute them again.

`unseen_kind` needs no run. Once every training pair has its objects, a test
object opens it when its input state holds a `kind`, as a string, that no
training object's input state has and that is not `unknown`. Its `path` is
`test`, `instances`, the object's index, `input_value`, `kind`. `expected`
lists the training objects' kinds and then `unknown`, and `actual` is the
object's kind. `instances` and `execute` list it for the test input, and so
do `status` and a refused `submit`. It follows the training objects as they
change.

Synthesized copies get none of the three.

### Synthesis

`static` synthesizes pairs from the training pairs and shows them to the model
before it predicts. Here that step is a tool the agent uses between learning
and predicting, and the test input waits until at least one pair has passed:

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
   The pair has passed when at least one copy is left. The terminal shows it,
   and the log keeps it under `synthesized`.

| Check                                                                                            | Code                                                              | What follows                                 |
| ------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------- | -------------------------------------------- |
| The routine can move and turn the pair's objects                                                 | `invalid_variation`                                               | The pair is skipped                          |
| Each copy has one statement, under the copy's name                                               | `unknown_instance`, `duplicate_instance_name`, `missing_instance` | The pair is skipped                          |
| The `x`, `y`, `width`, `height` and `volume` a statement gives are what the copy's cells measure | `state_mismatch`                                                  | The pair is skipped                          |
| A `color` that a statement gives as a number is the one color of the copy's cells                | `state_mismatch`                                                  | The pair is skipped                          |
| Nucleoid takes the statements and the rules, and the rules give every copy a state               | `nucleoid_error`, `no_object`, `unknown_object`                   | The pair is skipped                          |
| A copy's output state puts it at a column and a row of the canvas                                | `not_integer`, `out_of_range`                                     | The copy is left out of its synthesized pair |
| A copy's drawing is what its output state describes                                              | `drawing_mismatch`                                                | The copy is left out of its synthesized pair |
| A copy's drawing shows the figure of its training twins, or the input figure its state keeps     | `drawing_mismatch`                                                | The copy is left out of its synthesized pair |

A pair gets one attempt. Its statements are taken once and each copy is drawn
once, and a pair that keeps no copy is skipped like one whose statements are
refused. The answer that ends the attempt says `"skipped": true`, every later
call for the pair is refused as `synthesis_skipped`, and the next training pair
takes its turn. `workbench.synthesis.minimum` says how many pairs have to pass,
one by default; `required` in `remaining` counts those still missing, and any
further pair is `optional`. When every training pair has been skipped, the test
input opens all the same, so a synthesis that cannot pass never ends a run.
Statements for copies that were not asked for yet (`copies_undefined`), the same
statements again (`already_executed`) and a second drawing (`already_drawn`) are
refused and cost nothing. [Without the loop](#without-the-loop), a pair can have
any number of attempts, and none is needed.

Synthesis opens no check. A copy has no expected output, so what a variation
shows is whether the rules run over objects in other places and
orientations, what they make of them, and whether the agent's drawings fit
the states and the [figures](#figures) that the training objects show. The
`path` of a copy's `drawing_mismatch` is `synthesized`, the pair, the
variation, the copy's name, and what differs.

A new world model makes a variation's states stale until its statements are
handed in again, and new objects for a training pair forget that pair's
variations. A skipped pair stays skipped either way. A name that several objects
share needs `pair`, and where needed `variation`, to say which copy `render`
draws.

`workbench.synthesis.routines` lists the routines; a variation's number
counts them from 1. The default is `static`'s one routine: one cell right, one
cell down, a quarter turn clockwise.

```json
{
  "workbench": {
    "synthesis": {
      "routines": [{ "x": 1, "y": 1, "rotation": 90 }],
      "minimum": 1
    }
  }
}
```

A run without `synthesize` in `workbench.tools` offers none of this, and its
test input waits for the training pairs alone.

What differs from `static`:

- The agent decides which pairs to synthesize, and it reads the synthesized
  pairs in the tool's answers. `static` synthesizes every pair, and adds what
  is left to its prediction requests.
- One pair has to pass as long as one can. `static` goes on without any.
- A copy's name counts variations from 1, `<object>s1`. `static` counts from 0.
- A statement must give the place and size of the copy. `static` accepts a
  statement that still gives those of the object it was copied from.

### Circles

The model can get stuck and repeat its calls until the run ends, whether they
are refused or accepted. The workbench notices that: a call brings nothing new
when the agent has made the same call before in its session and the work stands
as it did then. After `workbench.repeats` such calls in a row, by default five,
the turn ends and the next one starts over: the harness opens a new session, the
workbench is emptied, and the agent gets the task again. In the old session the
model would read its own repetitions and go on with them. A refusal that uses up
a try in [the loop](#the-loop) is no such call, and starting over begins the
loop anew. A turn that ends this way counts among the `turns`. With `null` as
the setting, the agent never starts over.

### What stays with the program

The agent manages the flow. It does not get to decide the following.

- **The expected output.** It never enters the workbench. `flow.ts` reads it
  after the prediction is frozen.
- **The answer grid.** No tool takes one. The prediction is composed from the
  drawings, each placed where the rules put its object.
- **The state.** Only an accepted call changes the world model and the objects.
  A refused one can use up a try, skip a synthesized pair or end the loop, no
  more. Nothing changes after `submit`.
- **The loop.** The order of the steps, the tries of each grid and the one
  attempt of a synthesized pair, unless the run goes
  [without it](#without-the-loop).
- **The score.** The agent is told that the prediction is frozen, never
  whether it is right.

## Layout

```
arc.ts                     Entry point: arguments, exit status, failure box
arc.config.json            The default configuration, every setting spelled out
agent/
  opencode.jsonc           OpenCode: the model, the tool server, the tool policy
  pi.json                  Pi: the model
  qwen-code.json           Qwen Code: the model, the settings that leave it only the workbench
  reasoning.json           All three: what a request asks for when the model reasons
  agents/solver.md         The agent: its instructions, its steps and its permissions
  agents/solver-without-loop.md
                           The same, for a run without the loop
src/
  app.ts                   Composition root: builds a run from a configuration
  flow.ts                  One run: workbench, conductor, milestones, score
  builtins.ts              Imports every built-in implementation
  conductor/               Who manages the flow
    conductor.ts             The contract, the agent events, the registry
    harness.ts               What the harnesses share: options, home, environment, turns
    host.ts                  Starts the thread that hosts a harness, and talks to it
    worker.ts                That thread's side of the conversation with the host
    agent.ts                 Reads the agent file; composes the prompt for Pi and Qwen Code
    workbench.ts             Reaches the workbench from that thread
    reasoning.ts             Splits a chain of thought into its steps as it arrives
    opencode*.ts             OpenCode: its environment, its thread with one session, its events
    pi*.ts                   Pi, likewise
    qwen-code*.ts            Qwen Code, likewise
    attach.ts                Waits for an agent that is started elsewhere
  workbench/               What the agent works with
    workbench.ts             Dispatches calls, keeps the trace, answers refusals
    progress.ts              The world model and the objects so far, and what is still missing
    loop.ts                  The loop: the order of the steps, the tries, and what comes next
    attempts.ts              The instances that have failed under each declaration
    findings.ts              The checks
    tool.ts                  The `@tool` decorator, `Rejection`
    toolset.ts               The base of a tool set, `open` and `defined`
    nucleoid.ts              Runs the rules for the tools; a failure refuses a call, or drops a relabel
    tools/study.ts           puzzle, examples, grammar, components, status
    tools/modeling.ts        define, instances, execute
    tools/synthesis.ts       synthesize
    tools/composition.ts     render, submit
    schema.ts                The arguments of each tool
    server.ts                The tools over HTTP, as a Model Context Protocol server
    events.ts, settings.ts   What a call shows; the tool names and gates
  nucleoid/                Runs Nucleoid programs; composes them from a world model
  domain/                  Grids, the world model, object states, changes, variations, schemas
  data/                    Puzzles, the grammar, instruction datasets, the names of their kinds, and the search
  config/                  The configuration schema, loader and environment files
  core/                    Registry, decorators, validation, errors
  reporting/               Milestones, the terminal reporter, the run log
```

## Configuration

`arc.config.json` holds every setting with its default, except `puzzle_id`,
which [`/arc-dataset`](../README.md#arc-dataset-command) sets to the puzzle it
ran last. A setting left out takes its default, an unknown key is an error, and
`bun --no-env-file run start --print-config` prints what a run would use.
Paths start from `arc/agentic/`.

| Setting                        | Default             | Meaning                                                                                               |
| ------------------------------ | ------------------- | ----------------------------------------------------------------------------------------------------- |
| `puzzle_id`                    | `9af7a82c`          | The puzzle a run without an ID solves                                                                 |
| `paths`                        | see the file        | Puzzles, datasets, grammar, logs, environment files                                                   |
| `few_shot.scope`               | `all`               | `all` examples, or `puzzle`: the genesis ones and the puzzle's own                                    |
| `few_shot.search.model`        | `typesafe/jev-1.16` | The decision model of [the search](#the-search), by its OpenRouter name; `search: null` for no search |
| `few_shot.search.relevance`    | `0.5`               | The least `relevance`, from `0` to `1`, of the datasets that the search finds                         |
| `few_shot.search.results`      | `null`              | At most how many of them, from the top; `null` for all                                                |
| `reporter`                     | `terminal`          | What shows the run                                                                                    |
| `nucleoid`                     | `process`           | What runs Nucleoid: `executable`, `timeout` (seconds)                                                 |
| `conductor`                    | `opencode`          | Who manages the flow                                                                                  |
| `workbench.tools`              | all eleven          | The tools the agent is offered; `submit` must be among them                                           |
| `workbench.gate`               | `override`          | What open checks mean for a submission                                                                |
| `workbench.loop`               | `true`              | Whether the run has [the loop](#the-loop); the next two settings and `synthesis.minimum` belong to it |
| `workbench.retries`            | `3`                 | How many different sets of instances, and how many different declarations, may follow a failed one    |
| `workbench.instances_first`    | `true`              | Whether a different declaration waits until a grid has no set of instances left                       |
| `workbench.repeats`            | `5`                 | After how many [repeated calls](#circles) the agent starts over                                       |
| `workbench.synthesis.routines` | one, as in `static` | How each variation moves and turns the objects of a training pair                                     |
| `workbench.synthesis.minimum`  | `1`                 | How many synthesized pairs must pass before the rules run over the test input                         |

`reporter`, `nucleoid` and `conductor` each select a registered
implementation, by name alone or as `{"use": name, "options": {…}}`.

### Conductors

**`opencode`**, **`pi`** and **`qwen-code`** each run the agent in a harness, a
coding agent's program, through its SDK: one session a run, one message a turn.
`package.json` names the exact version of each SDK, because another one may
tell the model something else. All three take the same options, so
`conductor.use`, or `--conductor` for one run, is all that changes the harness.

| Option        | Default                         | Meaning                                                                                                      |
| ------------- | ------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| `agent`       | `null`                          | The agent file, `<config>/agents/<agent>.md`; `null` picks the one for the [loop setting](#without-the-loop) |
| `model`       | `openrouter/qwen/qwen4-35b-a3b` | The model, `<provider>/<model>`; OpenCode also takes `#<variant>` after it                                   |
| `reasoning`   | `false`                         | Whether the model [reasons](#reasoning) before it answers                                                    |
| `config`      | `agent`                         | The directory with the agent files and each harness's own configuration                                      |
| `home`        | `null`                          | Where the harness keeps its sessions and data; `null` picks `.<conductor>-home`                              |
| `workspace`   | `null`                          | Where each run gets its working directory; `null` picks a shared system directory                            |
| `turns`       | `3`                             | How many messages the agent may get                                                                          |
| `timeout`     | `3600`                          | Seconds the agent may take over all its turns                                                                |
| `environment` | `["OPENROUTER_API_KEY"]`        | The variables the harness inherits besides the system's own                                                  |

The harnesses differ in this:

|                                   | `opencode`             | `pi`                              | `qwen-code`                          |
| --------------------------------- | ---------------------- | --------------------------------- | ------------------------------------ |
| SDK                               | `@opencode/sdk`        | `@earendil-works/pi-coding-agent` | `@qwen-code/sdk`                     |
| Runs in                           | The conductor's thread | The conductor's thread            | A program that the thread starts     |
| Its file in `agent/`              | `opencode.jsonc`       | `pi.json`                         | `qwen-code.json`                     |
| Arguments that are not valid JSON | Refused                | Refused                           | [Repaired](#limits) where it can     |
| Cost in the summary               | What OpenRouter bills  | What OpenRouter bills             | Computed from the prices in its file |

A turn lasts until the agent calls no more tools, its prediction is frozen or it
goes [round in circles](#circles), whichever comes first. Once `submit` is
accepted, the conductor waits until the request that called it has reported its
usage, at most five seconds, then interrupts the session and closes the harness.
The interruption cuts off a request that is under way, which is at most one, and
ends the session for good: the next run in that home does not continue it. In
OpenCode, a call that such a request had already started fails with
`Tool execution interrupted`, which the run shows as an alert.

**`attach`** starts no agent. It prints where the workbench listens and the
`Authorization` header a request must carry, and waits until some agent has
submitted. Any client of the Model Context Protocol can attach: Streamable
HTTP, JSON answers, no session. Its options are `agent` and `model`, the
names the header and the log show, and `timeout`. It refuses the harnesses'
other options, so it needs a configuration of its own instead of `--conductor`.
An agent that attaches is not stopped when it goes round in circles.

```json
{ "conductor": { "use": "attach", "options": { "timeout": 600 } } }
```

### The agent

`agent/` is all a harness reads. The harness runs in a thread of this process,
or, with Qwen Code, in a program that the thread starts, and yet apart from
everything else on the machine:

- **Its own configuration.** Only `agent/` applies. In OpenCode, project and
  global configuration and Claude Code's files are switched off. Pi loads no
  extensions, skills, prompts or context files. Qwen Code takes
  `qwen-code.json` as its system settings, which overrule all others, and an
  empty environment file in the working directory keeps it from reading one in
  a directory above.
- **Its own home.** Sessions, data, cache and state go to
  `.<conductor>-home/`, so a run sees no login or session of a harness of your
  own. The key comes from the environment. Runs at the same time each need a
  `home` of their own, as the [batch runner](../README.md#parallel-local-run)
  gives them: when OpenCode starts, it continues every unfinished session in
  its home, even one that another run is working on, and runs that create the
  home's database at the same moment can fail. Pi and Qwen Code start each run
  with a new session.
- **An empty working directory**, made for the run under a path that names
  nothing private and removed afterwards. The model is told this path. In
  Qwen Code it holds a `.qwen` folder with two empty files.
- **A short environment.** The thread sees the system's variables, the proxy
  ones, and those named in `environment`. Nothing else of this process's
  environment reaches it.
- **Only the workbench's tools:** no files, no shell, no web. In OpenCode, the
  agent's permissions and the configuration's policy both deny everything but
  `arc_*`, and a call that a changed agent file leaves to a person is refused,
  since nobody is there to ask. Pi gets no other tools. Qwen Code's own tools
  are switched off by name in `qwen-code.json`, and a run fails before its first
  request when one of them is still offered.
- **The tools first.** The model is asked nothing before the harness has the
  workbench's tools. Without them after 30 seconds, the run fails.
- **Nothing left behind.** The thread ends with the run, and Qwen Code's
  program ends with the thread. OpenCode opens no port. A run that ends at its
  submission interrupts its session first, so the home keeps no unfinished
  session of it.
- **No file finder.** The thread keeps OpenCode from loading its file finder.
  The agent has no files to search, and on Linux the finder's native module
  crashed the process, with exit code 139, when the thread ended.

Each harness's file in `agent/` declares the default model with the request
fields `static` pins: temperature `0`, `top_p` `1`, `top_k` `1`, seed `42`, no
reasoning, and the one provider `coreweave/bf16` without fallbacks. A run
[with reasoning](#reasoning) replaces some of them.
Another model needs an entry in the file of the harness that is to run it, then
`--model`. The prices in the entry only feed the cost that the summary shows.
OpenCode and Pi use them when OpenRouter reports no cost, and Qwen Code always.

Every request also marks each tool with `"strict": false`. Without it, this
provider lets an answer with several calls run on to its limit of 65,536
tokens, which happened in each of 20 runs. OpenCode sends the field itself,
`supportsStrictMode` in `pi.json` makes Pi send it, and for Qwen Code the
conductor writes the tools into the request.

`agent/agents/solver.md` holds the agent's instructions and `steps`, the
number of model requests one message may take. Its `permissions` are for
OpenCode alone. `solver-without-loop.md` holds the same for a run
[without the loop](#without-the-loop). The two differ only in steps 5 to 7 of
"How to work", so a change to anything else goes into both.

### Reasoning

With reasoning, the model works out a chain of thought before each answer, a
[feature of OpenRouter](https://openrouter.ai/docs/guides/best-practices/reasoning-tokens).
It is off by default. `--reasoning` turns it on for one run and `"reasoning": true`
in the conductor's options for all, with every harness; `--no-reasoning` turns it
off again. The [ARC Benchmark](../README.md#github-actions-reporting) workflow
offers the same choice.

- **What changes.** The fields in `agent/reasoning.json` replace the model's own in
  every request: reasoning is on, and the sampling is what the
  [model's card](https://huggingface.co/Qwen/Qwen4-35B-A3B) recommends for it,
  temperature `1`, `top_p` `0.95` and `top_k` `20`. With the pinned sampling, the
  model often repeats itself until its answer is cut off, and with this one
  [much less often](#verification). The instructions, the tools, the seed and the
  provider stay the same.
- **What the model sees again.** Each harness sends the reasoning of all earlier
  answers back with the next request, so the conversation
  [grows faster](#limits).
- **What it costs.** Reasoning is billed as output and counts against the 65,536
  tokens of an answer. When it was [measured](#verification), a run cost two to
  three times as much and took two to three times as long. The terminal and the log
  count the reasoning apart from the output, except with Qwen Code, whose SDK counts
  the two together. When an answer is cut off at its limit, Qwen Code asks again
  without reporting it: the terminal then shows the lost chain of thought, but no
  count includes its tokens.
- **What a run shows.** Its header and its log say that the model reasons. The
  terminal shows each chain of thought in full, where it happens. Every paragraph
  is a step, and it appears as soon as the model has written it, while the model
  is still thinking:

  ```
      ↳ Reasoning
         1  Let's analyze the puzzle.
         2  Training pairs:
            1. Input: `[[1,1,1],[0,0,0],[0,0,0]]` → Output: `[[0,0,0],[1,1,1],[0,0,0]]` — the object moved down by one row.
            …
         3  So the transformation is: move the object down by one cell.
  ```

  The numbers start again with each chain of thought. Qwen Code reports a tool
  call only when it is complete, so the last step before a call appears with it.
  The log leaves the text out and keeps the number of tokens: one chain of
  thought can have thousands of steps, and the log is written anew at every event.

- **When it helps.** Puzzles with a dataset are nearly all solved without it. Of 12
  puzzles without one, it [solved](#verification) 7 in the latest test, and the
  runs without it 0 to 2.
- **`attach`** refuses the option, because the agent's own program decides.

### What the model reads

The agent reads instructions and tool descriptions alongside JSON data:

- **Prose that `agentic` writes:** the instructions in the
  [agent file](#the-agent), and the descriptions of the tools and their
  arguments. For Pi and Qwen Code it also writes the note that OpenCode adds
  after the instructions: the model's name, the date, the working directory
  and the platform.
- **Prose that the harness writes:** in OpenCode, that note. In Pi, the
  model's name and the working directory once more. In Qwen Code, the date,
  its version, the operating system, the working directory and a paragraph
  about permissions. Each also answers in prose when a call never reaches the
  workbench: an unknown tool, arguments that do not match a tool's schema, or,
  in OpenCode, the step limit.
- **JSON, as before:** the task message, the message that tells the agent to
  go on, and every answer of the workbench, with error codes and field
  paths instead of explanations.

The note does more than inform. By default the model runs without
[reasoning](#reasoning), so the remarks it writes between its calls are all it
works out in words. With the note it says before most steps what it is about to
do, and it corrects a refused call. Without the note it only calls tools, and
such a silent run often repeats one refused call until its turns are over. Even
the date in the note counts: with that of 2027-01-01 the model hardly wrote a
remark, with that of 2026-12-26 it wrote one in most steps. The counts are under
[Verification](#verification).

The examples follow `static`'s rule for the shared few-shot context: the agent
may read every instruction dataset, the running puzzle's own included.
Unlike the fixed pipeline, it reads only the ones it asks for.

The decision model of [the search](#the-search) reads JSON alone: the grids as
its context, and an operation such as `{"operation":"is_relevant",…}` for each
question.

## Decorators

| Decorator                  | Where                           | What it does                                                  |
| -------------------------- | ------------------------------- | ------------------------------------------------------------- |
| `@tool(definition)`        | every tool method               | Offers the method to the agent and checks its arguments       |
| `@requires(check)`         | every tool but `status`         | States a precondition: `open`, `defined`                      |
| `@serialized`              | `Workbench.call`, `restart`     | Runs the calls an agent sends at once one at a time, in order |
| `@recover(handler)`        | `Workbench.dispatch`            | Turns a refused call into the answer the agent reads          |
| `@retry(policy)`           | the harness's conversation      | Gives the agent another turn while it has not submitted       |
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
a method's other decorators.

**A conductor.** Implement `Conductor`, register it, and import the module in
`builtins.ts`:

```ts
@conductors.register("my-agent", Options)
export class MyAgent implements Conductor { … }
```

A conductor displays nothing. It reports `AgentEvent`s, and `flow.ts` calls
the milestones.

**A harness.** Extend `HarnessConductor` with the harness's name, the module of
its thread, and the variables that keep its files in the run's home. The module
opens one session and hands `serve` from `conductor/worker.ts` three functions:
`converse`, `interrupt` and `close`.

## Differences from the reference solver

|                    | `static`                                                       | `agentic`                                                            |
| ------------------ | -------------------------------------------------------------- | -------------------------------------------------------------------- |
| Order of the steps | Fixed in `flow.ts`                                             | The agent's, within [the loop](#the-loop)                            |
| Model calls        | The program's, one JSON answer each                            | The harness's, after two of the program's for the search             |
| Retries            | Separate budgets for learning and prediction                   | 3 more sets of instances a grid, then another declaration, 3 at most |
| Examples           | Selected by the program for each step                          | Searched first, then read on demand                                  |
| Kind names         | The codes of the dataset files                                 | Random, new in every run                                             |
| Synthesized pairs  | Made of every training pair, sent with the prediction requests | At least one, made with `synthesize`                                 |
| Model settings     | `src/lib/openrouter.ts`                                        | The harness's file in `agent/`                                       |
| Model input        | Messages built by the program                                  | A prose agent file and tool descriptions; JSON otherwise             |
| Score              | The whole grids                                                | Both grids cropped to their nonzero cells                            |
| Log                | The pipeline's stages                                          | The tool calls in order, then the final state                        |

The [batch runner](../README.md#parallel-local-run), which runs `agentic`, and
the dataset PDF belong to the workspace, not to `agentic`.

## Limits

- **The canvas.** The output is composed on a canvas that starts as large as
  the input and grows where an object reaches past it; `FIT` crops it to
  what is drawn. A blank row or column at the edge of an expected output can
  be out of reach either way, as in `0520fde7`, `8be77c9e` and `fafffa47`.
  The [score](../README.md#9-compare-the-result) and the check
  `output_mismatch` leave blank edges out, so these three can match, and
  nothing tells the agent that it chose the wrong canvas. The reference solver
  shares this limit and scores the whole grids.
- **The place of the figure.** The two crops do not show where a figure stands
  in its grid, so the right figure in a wrong place scores `0`. In `25ff71a9`,
  whose figure only moves down, the unchanged test input would match. The check
  `state_mismatch` still finds rules that misplace a training object, but
  nothing reports a misplaced test object.
- **The search.** It compares grids, not rules, so a dataset can look alike and
  yet not help. For 8 of 31 puzzles without a dataset, and for 10 in a second
  pass, none of those found was [related](#verification). The agent is told so and
  has the whole list. The search has not been shown to solve more puzzles.
- **The date.** OpenCode's [note](#what-the-model-reads) carries the date of the
  day, and the model [works differently](#verification) with another one. So
  compare two versions of the solver on the same day.
- **Lenient Nucleoid.** A rule that misspells a property often runs without
  an error and yields a wrong state. The checks catch what the training
  pairs can show, not more.
- **Kinds.** A [relabelled run](#kinds) is judged by what `state_mismatch`
  compares: place, size, count and [turn](#turns). A kind whose rules change
  only a color, or anything else not measured in the cells, is not told apart:
  such a wrong label opens no check, and several kinds can explain one object.
  A relabel changes one object, so no kind explains an object that disagrees
  only because another object of its pair has the wrong kind. Its
  `rule_mismatch` is withheld while the other object has `kind_mismatch`, but
  not when the other object agrees with its own cells and is therefore never
  relabelled. Two objects whose wrong kinds explain them only together both
  get `rule_mismatch`. A rule that reads `kind@first` does not see a relabel.
  A kind that the rules name only inside an expression, such as a list, is
  tried only when a training object has it.
- **Figures.** The [figure checks](#figures) know a figure only from the
  states and the witnesses. What the states leave unsaid they take as the
  twins show it, or as kept. When every witness is symmetric, a mirror image
  under unchanged states opens `drawing_mismatch` at `crop`, and the
  unmirrored drawing opens nothing. A recoloring that the rules state in no
  property does the same to an object without twins when no unchanged
  witness shows it. When one shows it, or when no witness is an unchanged
  figure, the cells rule does not hold, and an unchanged figure is compared
  at `outline` alone. At `outline`, colors are not compared. An object
  without twins is compared with its output state alone when it is not a
  kept figure, such as one that grows, or when the turn rule does not hold.
  A copy has twins only when a witness has its turned cells and its states.
- **Cost.** An agent takes many model requests for one puzzle, each with the
  conversation so far. The usage of a run sums the requests that were
  answered and had their calls carried out, the one that called `submit`
  among them. The request that the end of the run cuts off is not in it,
  and the run cannot tell whether the provider bills that request. The search,
  about half a cent with 138 datasets, is not in it either: its usage stands in
  its own section and under `search` in the log.
- **Long conversations.** Every request sends the whole conversation again.
  When it grows past about 400,000 tokens, OpenCode and Qwen Code have the model
  summarize it, with a prose prompt of their own, and go on from the summary. Pi
  did not at 490,000. On puzzles without a dataset, OpenCode did so in 4 of 12
  runs with [reasoning](#reasoning) and in 1 of 12 without it.
- **Loops.** The agent only starts over when its calls repeat
  [exactly](#circles), and [the loop](#the-loop) only counts what fails in
  Nucleoid. A run that keeps trying new calls that are refused before the rules
  run goes on until its `steps`, its turns or its time are over.
- **Repaired arguments.** Before Qwen Code calls the workbench, it repairs
  arguments that are not valid JSON: single quotes, a code fence, an end that
  is cut off. No setting stops it, so a call that OpenCode and Pi refuse can
  reach the workbench there. The
  [ARC instructions](../../.claude/rules/arc.instructions.md#json-data-in-json-data-out)
  accept that for Qwen Code alone. The workbench checks the repaired arguments
  like any others.

## Verification

The repository keeps no automated ARC tests. In `arc/agentic/`, use
`bun --no-env-file run typecheck` and `bun --no-env-file run lint`.
Past offline checks called no model:

- **The search.** A stand-in answered the requests of whole runs. With an
  answer, the terminal, the log and `examples` had the same datasets in the same
  order, also after the agent [started over](#circles). Without a key, and when
  the model could not be reached, refused the key, answered nonsense or did not
  answer for 30 seconds, one line said so and the run went on. With
  `search: null` it asked nothing.

- **The workbench.** The annotations of all 30 puzzle datasets were played
  through the tools, as an agent with their answers would. Every call was
  accepted, and 28 predictions matched exactly; the other two are the canvas
  limit above.
- **Checks.** The findings for a numeric `color` and for the output cells
  equal those of a second computation that shares no code with the first, on
  all 310 annotated objects of the 34 datasets. The annotations open none.
  With one cell repainted, each of the 97 objects with a numeric `color` got
  `state_mismatch` at `color`; with the output cells shifted by one column,
  188 objects got `cell_mismatch`.
- **Figures.** The findings for a turned training object and for a drawing
  equal those of a second computation on 66,899 cases: each of the 310
  annotated objects with its output turned and stated in nine ways, and
  drawn in up to ten, with the training objects of its dataset's other
  pairs as witnesses; as the twin of each of these nine, alone, beside
  those training objects and beside a witness that breaks the turn rule,
  drawn in six ways; and as an unchanged figure, turned by a quarter or
  not, beside a witness that keeps its colors, one that changes them, both
  or none, drawn in up to five. The annotated drawings open no finding at
  `crop` or `outline`. With one cell misplaced, 85 of 114 drawings opened
  one; in other colors, 133 of 310; mirrored, 79 of 310. None of the 16,037
  drawings that have the common output cells of twins opened a finding.
  Beside a witness that changes its colors, the 620 input figures turned as
  their states say opened none, in their own colors or in others; with one
  cell misplaced, 270 of 270 opened one at `outline`. Played through the
  tools under the default routine, 14 copies of three datasets were
  validated when drawn as the checks ask. Drawn as another figure of the
  same box and volume, which 13 of them have, none was.
- **Synthesis.** The copies and the synthesized pairs equal those of `static`'s
  own functions on every annotated pair of the datasets and every pair of
  its run logs: 1,508 variations under seven routines, and 40 pairs. From
  nine of `static`'s run logs, the statements and drawings recorded for
  synthesized instances were played through the tools: all 48 output states
  equal the recorded ones, and all 48 drawings were validated. One recorded
  variation was refused, because a statement in it gives the place of the
  object it was copied from. With statements rewritten mechanically from
  the annotated ones, the rules ran over the copies of 114 of the 120
  training pairs; the datasets' own validation rules refused the other six
  rewrites.
- **Examples.** The `changes` of all 34 datasets, 310 objects, equal those of
  a second computation that shares no code with the first.
- **Kind names.** In 200 loads of the 37 datasets, nothing but the names of
  their 40 kinds changed, and no two kinds of a load shared a name. Nucleoid
  gave all 360 annotated objects of three of these loads the states of the
  files. The annotations of the 33 puzzle datasets, played through the tools
  with the files' codes and with random names, got the same answers up to the
  names, also where an object was given a wrong kind.
- **The loop.** 177 scripted checks play the rules of [the loop](#the-loop):
  each way a step can fail, each refusal, both orders, and limits from 0 to 3. In
  74 games of random calls, 4,195 in all, a second implementation of the rules
  that shares no code with the first followed the workbench from call to call:
  which calls it had to refuse and why, how many tries were left, and when the
  loop ended with which declaration. The two never differed, every game reached a
  submission, and 32 loops ended. Of three errors built in on purpose, the games
  found each. The annotations of the 37 datasets still get through: 34 predictions
  match exactly, that of `017c7c7b` by way of the loop's end, and the other three
  are the canvas limit above. As long as nothing fails, every answer is as before
  except for the synthesized pair in `remaining`. With each harness, a scripted
  model used up its sets of instances, insisted on a new declaration, reached the
  end of the loop and had a synthesized pair skipped.
- **Without the loop.** The same 5,293 calls went to the workbench without the
  loop and to the solver as it was before the loop: 41 games of random calls, 43
  games whose rules put objects outside the canvas, and the annotations of the 33
  puzzle datasets. Every answer, every status and everything the run shows and
  logs had the same text. With each harness, two whole runs of a scripted model
  were the same too, down to the instructions and tools that the model got. With
  the loop left on, the comparison failed at once.
- **Reasoning.** With each harness, a scripted run without
  [reasoning](#reasoning) sent the same requests as the solver before it had the
  option, byte for byte apart from the random names of a run: 21 with OpenCode and
  20 each with Pi and Qwen Code. With reasoning, only `temperature`, `top_p`,
  `top_k` and `reasoning` differed, and the last request held the reasoning of
  every earlier answer. An unknown model and a missing or broken
  `agent/reasoning.json` ended the run before it sent the model anything.
- **The chain of thought in the terminal.** With each harness, the solver played
  ten scripted runs, nine of them with [reasoning](#reasoning), as it was before it
  showed the reasoning and as it is now. Up to the submission, the requests were the
  same byte for byte, and so were the log and everything else in the terminal, apart
  from random names and times. In some of these runs a request failed, a connection
  broke or an answer reached its limit in the middle of a thought, or the agent took
  a second turn or started over. A step appeared at most 0.13 seconds after the blank
  line that ends it. On Linux, the workflow's own step printed the same steps as on
  Windows, and a run that `timeout` ended kept those it had printed. In 21 runs with
  the default model, seven with each harness, 34,469 steps in the terminal were the
  thoughts that the harness had stored. The other 13,302 were one chain of thought
  whose answer was cut off at its limit, which Qwen Code does not store.
- **Circles.** The recorded calls of 64 whole runs with the default model were
  played through the workbench. The limit ended all 27 runs that had not
  matched, at call 16 in the median, which would have saved 4,476 calls. Of the
  37 runs that had matched, it ended one, which had repeated itself 55 times; in
  the others, at most 3 calls in a row brought nothing new. With each harness, a
  scripted model that repeated a read, a refused call, three calls in turn, two
  world models in turn or the status started over and was solved exactly, and
  one that never stopped repeating failed after its three turns. With the
  default model, the ARC Benchmark of 2026-12-25 ran its 34 puzzles once with
  each harness within one hour, without the limit and with it: 88 and 91 of 102
  matched, which one run each does not tell apart. With the limit, 11 runs
  started over and 8 of them then matched. Only 1 run instead of 7 took more
  than 60 requests, all runs together took 1,649 instead of 1,948, and the
  longest 213 seconds instead of 684. `0ca9ddb6` went round in circles in turn
  after turn, so starting over does not always help.
- **OpenCode.** Runs went end to end through the SDK, version 2.4.5,
  against a scripted stand-in for the model, with every outbound connection
  refused and recorded. They covered two puzzles solved exactly, refused
  calls, the synthesis of every training pair, a run without the
  `synthesize` tool, a second turn, an agent that never submits, the step
  limit, tools outside the workbench, a call left to a person, an unknown
  agent, an unknown model, a rejected key, a failing model, the time limit,
  and a workbench that is slow, cannot be reached or refuses the token.
  Nothing reached outside the machine, and no process or directory was left
  behind. A stand-in that reads the status ten more times after `submit`
  cost a run 24 model requests as long as runs waited for the agent to
  stop. Ending at the submission, such a run counts 13 requests, the
  submitting one among them. Each of 36 runs that ended there made one more
  request, which was over within 12 milliseconds and came to nothing: cut
  off in 32 runs and answered too late to count in four. One of those
  answers had started a call, which the interruption failed with an alert.
  Nothing reached the workbench after a submission. A `submit` refused
  twice left the run going, and a model that failed after the submission
  failed the run no more. Of two runs in a row on one home, the second was
  asked nothing for the session of the first, even with the first run's
  working directory put back. Closed without the interruption, that session
  took one request of the second run's model there. Sharing code with the
  other harnesses did not change what OpenCode sends: all 41 requests of three
  runs are the same as before.
- **Pi and Qwen Code.** Runs went end to end through their SDKs, versions
  1.11.0 and 0.1.61, against such a stand-in, on Windows and on Linux. They
  covered a puzzle solved exactly, refused calls, a second turn, an agent that
  never submits, the step limit, an unknown agent, an unknown model, a
  rejected key, a model that fails and recovers, the time limit, two answers
  of 195 KB at once, and a workbench that cannot be reached, stops or refuses
  the token. Nothing reached outside the machine, and an environment file in a
  directory above the run was not read. No process was left behind, not even
  by a run that the workflow's `timeout` killed.
- **The score.** The annotations of the 34 puzzle datasets, played through
  `arc.ts` with `attach`, all ended at difference `0`. With one cell in another
  color, or with an inner `0` filled, `fafffa47` ended at `1`, and with its
  objects erased at `4`, the size of the expected crop. The 554 results that the
  ARC Benchmark recorded from 2026-12-23 to 2026-12-25 were scored again: 491
  match as whole grids, 539 as crops, and none is lost. Of the 48 new matches, 47
  are right figures of `0520fde7`, `8be77c9e` and `fafffa47`, and one, of
  `ed36ccf7`, is the right figure in a wrong place.
- **The training outputs.** Before `output_mismatch` cropped the two grids, it
  stayed open on 7 of the 135 annotated training pairs, all of `0520fde7` and
  `fafffa47`; now it stays open on none. Played through `arc.ts`, with and
  without the loop, both puzzles are submitted without `override`. The check
  still found every output object (215) and every output cell (927) that was
  taken out of the annotations, one at a time. The other `output_canvas`, which
  it had found on 75 pairs, opens nothing.
- **`attach`.** A protocol client listed the tools, solved a puzzle, and was
  refused without the token, with a browser's `Origin` header, on another
  path and with `GET`.

Results with a real model come from the **ARC Benchmark** workflow, which the
workspace describes under
[GitHub Actions reporting](../README.md#github-actions-reporting). The checks
of "Checks" and "Figures" above that were added after its run of 2026-12-23,
and the end of a run at its submission, were not part of that run.

The counts of matching runs in this section compare whole grids, as the score did
until 2026-12-25, so `0520fde7`, `8be77c9e` and `fafffa47` could not match. A
benchmark scored by crops counts up to three more for the same answers.

Both crops were measured on 2026-12-26 (UTC) in 43 local runs with the default
model and the loop: one on each of the 34 annotated puzzles, and nine more on
`0520fde7`, `0ca9ddb6`, `8be77c9e` and `fafffa47`. 41 of the 43 matched, among
them 32 of the 34 first runs; as whole grids, 32 of the 43 would have. All eight
runs on `0520fde7` and `fafffa47` matched and were submitted without `override`,
where whole grids would have left `output_mismatch` open every time. No run chose
another `output_canvas` than its puzzle's dataset. In the two misses, one on
`28bf18c6` and one on `8be77c9e`, the test object's output state was right, and
the model drew the right size and number of cells in the wrong places, which no
check finds.

Pi and Qwen Code were compared with OpenCode on 2026-12-25, with the default
model.

- **The benchmark.** The **ARC Benchmark** workflow ran its 33 puzzles once with
  each harness. OpenCode and Pi matched 29 exactly and Qwen Code 28, no clear
  difference in one run each. None of the three matched `0520fde7`, `8be77c9e`
  and `fafffa47`. OpenCode also missed `28bf18c6`, Pi `3aa6fb7a`, and Qwen Code
  `0ca9ddb6` and `0d3d703e`.
- **A rule that asks for remarks** was tried in `solver.md` the same day and
  taken out again: say before each step what you are about to do, and after a
  refused call what was wrong and what you change. The benchmark matched 30, 29
  and 27 with it, together 86 of 99 as before. The model wrote a remark in at
  least half of its steps in 95 of the 99 runs instead of 82, but more runs got
  [stuck](#circles): 10 took more than 60 requests instead of 3.
- **Without the note.** Before Pi and Qwen Code got OpenCode's
  [note](#what-the-model-reads), local runs on the six puzzles of the
  [batch runner](../README.md#parallel-local-run) matched all six exactly with
  OpenCode and four each with Pi and Qwen Code. In three more runs each on
  `3aa6fb7a` and `0ca9ddb6`, OpenCode matched in 5 of 6, Pi and Qwen Code in 1
  of 6 each.
- **Remarks.** On `3aa6fb7a` and `0ca9ddb6`, eight runs each were cut off after
  five steps. The model wrote a remark in at least half of its steps in 6 runs
  with OpenCode, 8 with Pi and 6 with Qwen Code. Without the note and Qwen
  Code's own startup context, it did so in none of 8 runs with Pi and none of 8
  with Qwen Code.

Random kind names were compared with the files' codes in 101 local runs of
the default model on 2026-12-25, over the 33 annotated puzzles. With the codes
44 of 51 runs matched exactly, with random names 44 of 50. In 47 of these 50
the agent took the name from the puzzle's own example, and no check found a
wrong kind in any run.

The loop was compared with the workbench without it on 2026-12-25, with the
default model and each harness, one run per puzzle and version.

- **Puzzles without a dataset.** Of 60 runs on 20 training puzzles, 15 matched
  exactly with the loop and 14 without it, which is no clear difference. With
  `"instances_first": false`, 12 matched. A run with the loop cost $0.064 instead
  of $0.043. 17 runs with the loop and 12 without it never got as far as running
  the rules over the training pairs, which the loop cannot change.
- **Clearer refusals** came after these runs. The model had often read the
  refusal of an early `define` as a judgement on its declaration: 47 of the 79
  declarations refused that way never came back.
- **The benchmark's puzzles.** 19 of 20 runs matched with the loop and 20 of 21
  without it, before the key's daily limit ended the batch.

[The search](#the-search) was measured on 2026-12-26 (UTC), when it still found
the five closest of 38 datasets. For 48 training puzzles without a dataset, 31 of
them drawn at random, the datasets that show the same kind of transformation had
been noted before any search ran: 2.7 of the 38 on average.

- **What it finds.** At least one related dataset was among the five for 41 of the
  48 puzzles, and it came first for 24. A random order would give about 15 and 3.
  On the 34 annotated puzzles, the puzzle's own dataset always came first. A
  search read 35,000 tokens, cost $0.0007 and took 0.8 seconds.
- **How much it varies.** Equal requests get slightly different probabilities.
  Second searches for the 31 random puzzles moved a `relevance` by 4 points in the
  median and by 22 at most. A related dataset was then among the five for 26 of
  them instead of 27, but first for 10 instead of 15.
- **Which model.** Six decision models of OpenRouter made the same searches, with
  another wording than the final one:

  | Model                           | Related one first | Among the five | 100 searches |
  | ------------------------------- | ----------------- | -------------- | ------------ |
  | `typesafe/jev-1.16`             | 20 of 48          | 44 of 48       | $0.07        |
  | `typesafe/jev-1.13`             | 22                | 41             | $0.15        |
  | `perplexity/pplx-decider-v1.2`  | 21                | 39             | $0.08        |
  | `google/gemini-decision-2`      | 24                | 38             | $0.28        |
  | `perplexity/guardian-1-decider` | 15                | 30             | $0.08        |
  | `openai/gpt-6-luna-decisions`   | 15                | 25             | $0.32        |

  With a standard error of about three puzzles, the first four do not differ
  clearly, and `jev-1.16` is the cheapest of them. It was picked on these
  puzzles, so expect a little less on others. `nvidia/nemotron-3.5-decision-8b`
  answered none of 20 searches within two minutes.

- **What it reads.** Whole grids did best. With each row as a string of digits, 42
  of 47 puzzles had a related dataset among the five, with the rules added 41 of
  48, with the first two pairs of each dataset alone 34, and with the names of
  patterns that a program finds in the grids 33. The order of the datasets in the
  request hardly mattered: 42 and 40 in two others.
- **Whole runs, new puzzles.** Each of the 31 random puzzles ran once with the
  search and once without it, with the default model and the loop. With it, 8 were
  solved, without it 11. Of the 9 puzzles with different results, 3 were solved
  only with it and 6 only without it, which can be chance (p = 0.51). So the search
  has not been shown to solve more puzzles, or fewer. The runs with it cost $2.04
  in all instead of $3.08, and took 207 seconds in the median instead of 352.
- **What holds these runs back.** It is rarely a missing example. The agent opened
  a related dataset in 28 of the 31 runs with the search and failed in 22 of them.
  Without the search it opened one in 24 and failed in 16.
- **Whole runs, annotated puzzles.** With the search, 65 of 68 runs matched: 34 of
  34 on one computer and 31 of 34 in the ARC Benchmark workflow. The agent read
  two examples in the median. Two more runs gave a match and, on `b1948b0a`, a miss:
  the output state had the new color, the model drew the old one, and no check
  compares them.

Since 2027-01-01 the search finds every dataset with a `relevance` of at least
50 %. That day it ran for 44 puzzles without a dataset, 31 of the training puzzles
above and 13 evaluation puzzles, twice with equal requests over 138 datasets.

- **What it finds.** 7.2 datasets on average in the first pass and 6.8 in the
  second, between 1 and 19. No puzzle went without.
- **Related ones.** At least one related dataset was among them for 23 of the 31
  training puzzles in the first pass and for 21 in the second. As many datasets
  drawn at random would give about 9. The notes on what is related are older than
  many of the 138 datasets, so the real numbers can be higher.
- **Their own dataset.** For all 134 training puzzles that have one, one search
  each found it first, with a `relevance` of 99 %. They got 4.1 datasets on
  average, between 1 and 13.
- **How much it varies.** Between the two passes, 3 datasets a puzzle moved across
  the 50 % in the median, and 9 at most. Only 2 of the 44 puzzles got the same
  list twice.
- **Another value.** Hours earlier, one search each for 45 puzzles over 131
  datasets had kept every score, 32 of them for training puzzles:

  | Found                     | Datasets a puzzle | Puzzles with none | With a related one |
  | ------------------------- | ----------------- | ----------------- | ------------------ |
  | `relevance` at least 80 % | 0.4               | 32 of 45          | 1 of 32            |
  | at least 70 %             | 1.3               | 17                | 9                  |
  | at least 60 %             | 2.7               | 1                 | 18                 |
  | at least 50 %             | 6.0               | 0                 | 22                 |
  | at least 40 %             | 13.9              | 0                 | 28                 |
  | the five closest          | 5                 | 0                 | 24                 |

- **What it costs.** A search read about 120,000 tokens and cost $0.005. Both grow
  with the number of datasets.
- **Whole runs, annotated puzzles.** 30 puzzles that have a dataset each ran once
  with this setting and once with the five closest, as before. 27 and 25 matched, 2
  puzzles only with this setting and none only with the five, which can be chance
  (p = 0.50). A run took 53 seconds in the median either way, and all 30 cost $0.46
  and $0.51.
- **Whole runs, new puzzles.** 16 training puzzles without a dataset ran with this
  setting and with the five closest, 11 of them twice, the second time with another
  date in the note, as described below. Of the 27 runs each, 2 matched with this
  setting and 2 with the five, on four different puzzles. So the setting has not
  been shown to solve more new puzzles, or fewer. A run took 167 seconds in the
  median instead of 232, and all 27 cost $2.02 instead of $2.38.

The date in OpenCode's [note](#what-the-model-reads) was tested on 2027-01-01,
because the model hardly wrote a remark that day. Two copies of the solver that
differ only in that date ran the same 12 training puzzles without a dataset,
without reasoning.

- **What the model writes.** In nine runs on five of them, cut off after a minute, it
  wrote 3 remarks in 76 requests with `Fri Jan 01 2027` in the note and 80 in 99
  with `Sat Dec 26 2026`. The whole runs with the second date had a remark in at
  least half of their requests, all 24 of them.
- **What it solves.** Of 23 pairs of whole runs, 3 matched with the date of December
  and 1 with that of the day, which can be chance (p = 0.63). So that date brings
  the remarks back, but has not been shown to solve more puzzles. The rule that
  asks for remarks, above, had not done so either.
- **What stays open.** On 2026-12-26, 9 of 24 runs of these 12 puzzles had matched,
  with and without the search. The date alone does not explain the difference, and
  neither does the number of datasets: with only the 38 of that time, and the date
  of the day, 1 of 24 puzzles was solved.

[Reasoning](#reasoning) was measured on 2026-12-26 (UTC) with the default model, the
loop and OpenCode. 12 annotated puzzles and 12 training puzzles without a dataset,
all drawn at random, ran once with it and once without it. A run still going after
thirty minutes was ended, as the ARC Benchmark workflow does.

- **Annotated puzzles.** With reasoning, all 12 runs matched, without it 10. A run
  took 69 seconds in the median instead of 40 and cost $0.009 instead of $0.004.
  With reasoning, Pi and Qwen Code matched too, in 3 runs of 3 each.
- **Puzzles without a dataset.** With reasoning, 8 of 12 runs matched, without it 7.
  A run took 543 seconds in the median instead of 217 and cost $0.12 instead of
  $0.06. Three of the runs with reasoning were ended after thirty minutes, and none
  of the others.
- **The benchmark.** The ARC Benchmark workflow then ran its 34 annotated puzzles
  once each way. With reasoning, all 34 matched, without it all but `aedd82e4`. A
  run took 76 seconds in the median instead of 22, at most 400 instead of 100, and
  cost $0.013 instead of $0.005.
- **Together**, 54 of 58 runs matched with reasoning and 50 without it. Of the 8
  pairs of runs with different results, 6 were solved only with it and 2 only
  without it, which can be chance (p = 0.29). So these runs do not show that
  reasoning solves more puzzles.
- **The sampling.** With the pinned sampling, the model went round in circles in 7
  of 12 long thoughts, those of more than 20,000 characters, until the answer was
  cut off at 65,536 tokens. With the sampling of its card, it did so in 7 of 109, in
  3 of the 24 runs.
- **On 2027-01-01,** the 12 puzzles of the test of the date ran once with reasoning,
  the date of the day and the new setting of the search: 7 matched. Without
  reasoning, none had matched with the date of the day (p = 0.02) and 2 with that of
  December (p = 0.13). So on new puzzles reasoning probably helps, though 12 are few.
  A run took 668 seconds in the median and cost $0.13, without reasoning 158 and 250
  seconds, $0.06 and $0.08. Four of the runs with reasoning were ended after thirty
  minutes.
