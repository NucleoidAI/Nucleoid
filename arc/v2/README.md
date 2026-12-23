# ARC v2: the pipeline as skills of one OpenCode plugin

The v2 solver in the [ARC workspace](../README.md) is an OpenCode plugin.
Every step of the [reference solver](../v0/) is a skill, a `SKILL.md` in
[`skills/`](skills/), and the code of a step is a tool that the plugin
registers. A run is a single call to OpenCode: the runner calls the plugin's
`solve` once, the plugin opens one session for one agent and sends it one
message, and OpenCode manages the control flow from there. The agent loads a
step's skill when it reaches the step and calls the step's tool. No
TypeScript decides which step comes next. **One solve is many model
requests**, and each can incur a charge.

## Run

Use Node.js 24.11.1 or newer, Bun and the Nucleoid executable. From the
repository root:

```powershell
cargo build
Set-Location .\arc
bun --no-env-file install --frozen-lockfile
```

Paths below are relative to `arc/v2/`. `NUCLEOID_EXECUTABLE` overrides the
default `../../target/debug/nucleoid` executable.

Set `OPENROUTER_API_KEY` in the process environment or in the optional,
Git-ignored `arc/.env` that the workspace shares. Existing process variables
take precedence. `--no-env-file` disables Bun's automatic loading only: the
runner itself reads `../.env`, or the file that `DOTENV_CONFIG_PATH` names.

From `arc/`, this command makes **paid** calls:

```powershell
bun --no-env-file run v2 0ca9ddb6
```

In `arc/v2/`, `bun --no-env-file run start` takes the same argument. The
puzzle ID is required: v2 has no default puzzle and reads no puzzle from
stdin. The runner reads `../data/training/<id>.json` and writes
`logs/<id>.log.json`. The exit code is the cell and shape difference summed
over the test inputs and capped at 255; zero means an exact match. An error
exits with 1.

## How a run goes

1. **The runner.** `arc.ts` checks the argument, opens the run log and reads
   the puzzle. It makes a run directory outside the user profile, in
   `%PUBLIC%` on Windows and in the system's temporary directory elsewhere,
   with a working directory, a home and a temporary directory for OpenCode.
   It replaces the process environment by a short list: `PATH`, the system
   variables a child process needs, the color settings, those three
   directories, the key and the Nucleoid executable. The run directory is
   removed when the run ends.
2. **The host.** `src/app.ts` starts an OpenCode host in the runner's
   process, with the plugin and with `opencode.json` as its whole
   configuration, and waits up to 30 seconds for the plugin and the model.
   The host fetches no model list, and its requests reach the network only
   when they ask for chat completions.
3. **The one call.** The runner calls the plugin's RPC method `arc.solve`
   with the training pairs and the test inputs. The method's input takes a
   test input and nothing beside it, so no expected output can come along.
4. **The one message.** In `solve`, `src/plugin.ts` opens one session for
   the agent `solver` and sends it one message: the JSON document of the
   task, with the skill `solve` attached. Nothing prompts the session again:
   there is no second turn, no session per step and no subagent.
5. **OpenCode's loop.** OpenCode asks the model, carries out the tool calls
   of its answer, hands the answers back and asks again, until the model
   answers without a tool call or a [bound](#bounds-and-failures) ends the
   session. The agent loads skills with OpenCode's own `skill` tool and
   calls the plugin's step tools.
6. **The result.** When the session goes idle, or when the agent goes on
   after its last prediction, `solve` returns one output grid for each test
   input. When a test input has no prediction, it fails with an error code
   and with what was still open.
7. **The score.** Only now does the runner read the expected test outputs.
   `src/flow.ts` compares them with the predictions and finishes the log.

## Steps

A skill is a folder in `skills/` with a `SKILL.md` in the format that
OpenCode loads: front matter with the folder's `name` and a `description`,
then the instructions of the step. The files are written and edited by hand.
The plugin registers each one under the address `skill://<name>`, and
OpenCode lists it for the model with its description. One more skill,
`solve`, comes with the message: it gives the order of the steps below and
tells the agent to load a step's skill when it first reaches the step.

| Reference function, in flow order                                                    | Skill                     | Tool                      | The agent gives                                               | The tool does                                                                                                                                                                                                     |
| ------------------------------------------------------------------------------------ | ------------------------- | ------------------------- | ------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `learning.induce`                                                                    | `learning-induce`         | `learning_induce`         | The class declaration, the declarations and the output canvas | Runs the class and the rules in Nucleoid without objects, so that a diagnostic refuses the call, and keeps the world model                                                                                        |
| `learning.segment`                                                                   | `learning-segment`        | `learning_segment`        | A training pair and its objects, as full-size masks           | Checks the sizes and the cells, names each object, measures it with `Matrix.measure`, and answers with its name, measurements, crop and silhouette                                                                |
| `object.orientation`                                                                 | `object-orientation`      | none                      | Nothing                                                       | The agent decides the orientation that the object's implementation passes                                                                                                                                         |
| `object.implementation`, `learning.instantiate`, `prediction.instantiate`            | `object-implementation`   | `object_implementation`   | An instance name and its implementation                       | Runs the class and the implementation in Nucleoid and answers with the input state                                                                                                                                |
| `object.execute`, `object.attach`                                                    | `object-execute`          | `object_execute`          | A training pair, the copies of a pair, or a test input        | Runs the rules over those objects with `Object[:]` and answers with their output states, those of a training pair compared with the objects' output cells                                                         |
| `augmentation.synthesize`                                                            | `augmentation-synthesize` | `augmentation_synthesize` | A training pair                                               | Copies each object of the pair, moved one cell right and one down and turned 90°, onto one shared canvas, names each copy `<name>s0`, measures it and answers with the copies                                     |
| `prediction.render`, `augmentation.validate`, `augmentation.compose`, `Matrix.merge` | `prediction-render`       | `prediction_render`       | An instance name and its output drawing                       | Crops the drawing, places it at the `x` and `y` of the output state and compares it with that state. A copy that differs is dropped, and the pair's last copy composes the synthesized pair                       |
| `prediction.separate`                                                                | `prediction-separate`     | `prediction_separate`     | A test input                                                  | `Matrix.separate(input, 8, false, 0)`, and answers with the groups                                                                                                                                                |
| `prediction.segment`                                                                 | `prediction-segment`      | `prediction_segment`      | A test input, a group and its objects, as full-size masks     | Checks, names and measures them as for training                                                                                                                                                                   |
| `Matrix.merge`, `Matrix.canvas`                                                      | `prediction-compose`      | `prediction_compose`      | A test input and, to pass over open checks, `override`        | Merges the drawings in the order of the objects, applies `EXACT` or `FIT`, and keeps the result as the prediction of that input. Refused while a [check](#checks) is open. The last prediction freezes the answer |

- Copies and test objects go through `object-orientation`,
  `object-implementation`, `object-execute` and `prediction-render` like
  training objects.
- Every test input is solved. The reference solver solves the first.
- An object is named `o` and twelve digits, from one counter for the run.
- The order is the agent's. A tool refuses only what it cannot carry out,
  such as rules run before a world model exists, and a prediction while a
  [check](#checks) is open.
- Calls that the model makes together are carried out one at a time, in the
  order it wrote them.

`src/steps.ts` holds the state of a run and the code of each step, and
`src/tools.ts` the arguments and descriptions of the tools.

## What the model reads

Every request of the session carries these parts. The sizes are those of
`3aa6fb7a`.

| Part           | Content                                                                                             | Characters        |
| -------------- | --------------------------------------------------------------------------------------------------- | ----------------- |
| System message | The agent's `system` text from `opencode.json`, then what OpenCode adds                             | 4,562             |
| User message   | The skill `solve` in OpenCode's frame, then the JSON document                                       | 5,937 and 240,267 |
| Tools          | The nine step tools and OpenCode's `skill`, each with a description and the schema of its arguments | 9,227             |
| Conversation   | What the model wrote and called before, and an answer for each call                                 | grows             |

The JSON document, here shortened:

```text
{"control_id":"…","operation":"solve","grammar":"…","few_shot":[…],"train":[{"pair":1,"input_matrix":[…],"output_matrix":[…]}],"test":[{"test":1,"input_matrix":[…]}]}
```

`control_id` is a fresh identifier, `grammar` is [`../arc.ebnf`](../arc.ebnf),
and `few_shot` holds every [instruction dataset](../README.md#instruction-datasets)
as the shared loader `../dataset/dataset.ts` gives it, unchanged. As in the
other solvers, that includes the running puzzle's own annotated pairs, so a
run is not a held-out test. `train` and `test` are the puzzle, and no test
entry has an output.

- **Prose that v2 writes:** the eleven skills, the descriptions of the nine
  tools and of their arguments, and the agent's `system` text.
- **Prose that OpenCode writes:** in the system message, the model's name
  and IDs, three sentences on skills, the list of the eleven skills with
  their descriptions, the date, and the working directory, the platform and
  a temporary directory of the run; the `<skill_content>` frame around a
  skill, which names its base directory `skill://<name>`; the description of
  the `skill` tool; its answer to a call of a tool that is not on offer; and
  its notice that the step limit is reached. OpenCode's own instructions for
  a coding agent are not sent, because the agent has a `system` text.
- **JSON:** the task document and every answer of a step tool.

OpenCode sends the user message as two parts in the first request, the
skill and the document. In every later request it sends the same message as
one string, the skill and then the document with nothing between them. The
document is the same, character for character.

### Tool answers

A step tool answers with one JSON document and no prose:

```text
{"ok":true,"pair":1,"instances":[{"instance_name":"o000000000000","input_measurement":{"x":1,"y":1,"width":2,"height":2,"volume":3},"input_crop_matrix":[[8,0],[8,8]],"input_silhouette_matrix":[["A",0],["A","A"]]}],"checks":[],"open":{"learning-segment":{"pairs":[2]},"object-implementation":{"instances":["o000000000000"]}}}
{"ok":false,"error":"missing_world_model","issues":[{"code":"missing_world_model","path":[],"expected":{"skill":"learning-induce"}}]}
{"ok":false,"error":"nucleoid_error","issues":[{"code":"nucleoid_error","path":[]}],"diagnostic":"SyntaxError: Unexpected ':' (line 19, column 20)"}
```

`{"ok": true}` carries the step's result, for some steps their
[`checks`](#checks), and `open`: what still has work, by skill.

| Skill in `open`           | Targets                         | Listed while                                                                                                                                     |
| ------------------------- | ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| `learning-induce`         | `world_model`                   | No world model is set                                                                                                                            |
| `learning-segment`        | `pairs`                         | The training pair has no objects                                                                                                                 |
| `object-implementation`   | `instances`                     | The object, copy or test object has no input state                                                                                               |
| `object-execute`          | `pairs`, `synthesized`, `tests` | An object of the pair has no output state; the pair's copies are not run; a group of the test input has no objects, or an object no output state |
| `augmentation-synthesize` | `pairs`                         | The pair is not copied                                                                                                                           |
| `prediction-render`       | `instances`                     | The copy is not validated, or the test object has no drawing                                                                                     |
| `prediction-separate`     | `tests`                         | The test input has no groups                                                                                                                     |
| `prediction-segment`      | `groups`                        | The group has no objects                                                                                                                         |
| `prediction-compose`      | `tests`                         | The test input has no prediction                                                                                                                 |

`{"ok": false}` refuses the call and changes nothing. Each issue has a
`code`, the `path` of the argument it is about and, where it helps,
`expected` and `actual`. Nucleoid's diagnostic has a field of its own.

| Error                                                                                                                                             | Refuses                                                                                                                       |
| ------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| `invalid_arguments`                                                                                                                               | Arguments that do not match the tool's schema                                                                                 |
| `unknown_pair`, `unknown_test`, `unknown_group`, `unknown_instance`                                                                               | A number or a name that the run does not have                                                                                 |
| `missing_world_model`, `missing_objects`, `missing_groups`, `missing_implementation`, `missing_output_state`, `missing_drawing`, `missing_copies` | A step before the step it builds on; `expected` names that step's skill and its targets                                       |
| `size_mismatch`                                                                                                                                   | An instance matrix of another size than its grid                                                                              |
| `cell_mismatch`                                                                                                                                   | An input instance matrix with a nonzero cell that its grid does not have there; at most eight cells of an instance are listed |
| `checks_open`                                                                                                                                     | A prediction while a [check](#checks) is open, without `override`; `issues` lists the checks                                  |
| `nucleoid_error`                                                                                                                                  | Code that Nucleoid refuses, with its `diagnostic`                                                                             |
| `invalid_state`, `unexpected_instance_id`, `invalid_object_count`                                                                                 | States that Nucleoid returns in another shape, under another name or in another number                                        |
| `negative_output_position`, `output_canvas_too_large`                                                                                             | A drawing placed left of or above the canvas, or on one of more than 1,000 cells a side                                       |
| `training_instance`                                                                                                                               | A drawing for a training object, whose output cells are given                                                                 |
| `already_synthesized`, `already_implemented`, `already_executed`, `already_rendered`, `dropped_copies`, `dropped_instance`                        | A second try at a step of synthesis, or a step for a copy that was dropped                                                    |
| `run_ended`, `not_running`                                                                                                                        | A call after the run has ended, or while no run is going on                                                                   |
| `prediction_frozen`                                                                                                                               | A call after every test input has its prediction; it [ends the run](#bounds-and-failures)                                     |
| `execution_failed`                                                                                                                                | A step that failed for a reason outside the call; it ends the run                                                             |

### Checks

The answers of `learning_segment`, `prediction_segment`, `prediction_compose`,
`object_execute` for a training pair and `prediction_render` for a test
object have `checks`: what does not agree with the puzzle yet. As in
[v1](../v1/README.md#checks), an open check refuses nothing at first:

```text
{"ok":true,"pair":1,"instances":[{"instance_name":"o000000000000","output_value":{…}}],"checks":[{"code":"state_mismatch","path":["train",1,"o000000000000","output_value","x"],"expected":0,"actual":1}],"open":{…}}
{"ok":false,"error":"checks_open","issues":[{"code":"state_mismatch","path":["train",1,"o000000000000","output_value","x"],"expected":0,"actual":1}],"override":"available"}
```

| Check                  | Open while                                                                                                       | `expected`             | `actual`                                                                 |
| ---------------------- | ---------------------------------------------------------------------------------------------------------------- | ---------------------- | ------------------------------------------------------------------------ |
| `uncovered_cells`      | A nonzero cell of a training input or of a test input's group is in no object                                    | `0`                    | The `count` of those cells and the first eight as `cells`, each `[x, y]` |
| `state_mismatch`       | A training object's output state differs in `x`, `y`, `width`, `height` or `volume` from its cells in the output | What the cells measure | The state's value                                                        |
| `drawing_mismatch`     | A test object's placed drawing differs in one of them from its output state                                      | The state's value      | What the drawing measures                                                |
| `missing_output_state` | A training pair has not run under the present rules; only `prediction_compose` lists it                          | The skill and the pair | none                                                                     |

An object without a cell in the output, or in its drawing, is compared in
`volume` alone. `prediction_compose` takes the checks of every training pair,
of the test input's groups and of its drawings together and refuses with
`checks_open` while there is one. A world model can be right all the same,
for example when it leaves `volume` as it was on purpose. So
`override: true` composes the prediction anyway, and the answer lists the
checks that it passed over.

### Nothing of this machine

Skills have `skill://` addresses and no file paths. The session runs in the
run directory, outside the user profile, with a home of its own, so the
working directory that OpenCode names is a random folder of that directory.
The plugin removes the header `x-opencode-project`, a hash that OpenCode
makes of that path. The agent is offered the step tools and `skill` and no
other tool: it has no files, no shell and no web.

### The model

`opencode.json` pins OpenRouter's `qwen/qwen4-35b-a3b` to the provider
`coreweave/bf16` without fallbacks, with reasoning off, `temperature: 0`,
`top_p: 1`, `top_k: 1`, `seed: 42` and both penalties at `0`, as
[v1](../v1/agent/opencode.jsonc) does, and asks for no `response_format`: the
model answers with tool calls. `X-OpenRouter-Cache: false` turns
OpenRouter's response cache off, and the host refuses a response that the
cache served. Compaction is off, so the conversation is never summarized,
and a tool answer reaches the model whole.

## Bounds and failures

- **Steps.** `steps` of the agent in `opencode.json`, 300, bounds the model
  requests of a run. At the limit OpenCode offers no tools, and a run that
  still lacks a prediction fails with `step_limit`.
- **Time.** A run has one hour. Then the plugin interrupts the session, and
  a run that still lacks a prediction fails with `timeout`.
- **The frozen answer.** Once every test input has a prediction, all of them
  are final. The last `prediction_compose` answers with `"frozen": true`,
  and the agent may still say that it is done. When it goes on instead, with
  a step tool, a skill or a tool that is not on offer, the plugin interrupts
  the session. The run is completed all the same, and the limits on steps,
  time and repeated refusals no longer fail it.
- **No extra requests.** The session has a title from the start, so
  OpenCode asks the model for none.
- **Repeated refusals.** The third refusal in a row of the same call, with
  the same arguments, ends the run with `repeated_refusal`.
- **An early stop.** A session that goes idle before every test input has a
  prediction fails the run with `incomplete`, or with `session_failed` and
  OpenCode's reason when the model could not be reached.
- **A step again.** Until the answer is frozen, a step that runs again
  replaces its earlier result and clears what was built on it. A new world
  model keeps the segmented objects and clears their implementations, states
  and drawings. Objects segmented again get new names.
- **Synthesis** is the exception. A pair is copied once, and each copy has
  one implementation, one run of the rules with the pair's other copies and
  one drawing. A copy that fails is dropped and never tried again, and a
  dropped copy never stands in the way of a prediction. The copies that are
  left and validated make the synthesized pair.
- **OpenCode's retries.** OpenCode repeats a model request that the provider
  failed to answer, up to ten times and a few seconds apart. The terminal
  shows each retry.

A failed run names its error and what was still open, by skill, as `open`
does:

```text
step_limit · still open: learning-segment {"pairs":[2]}, object-execute {"pairs":[1,2],"tests":[1]}, prediction-compose {"tests":[1]}
```

| Error              | The run ended because                                                                   |
| ------------------ | --------------------------------------------------------------------------------------- |
| `incomplete`       | The session went idle with a test input that has no prediction                          |
| `step_limit`       | The session reached the agent's `steps` with a test input that has no prediction        |
| `timeout`          | The hour was over with a test input that has no prediction                              |
| `repeated_refusal` | The same call was refused three times in a row                                          |
| `session_failed`   | OpenCode could not go on, for example because the key was refused                       |
| `execution_failed` | A step failed for a reason outside its call, such as a Nucleoid executable that is gone |
| `report_failed`    | The terminal or the log could not take an event                                         |
| `plugin_failed`    | The plugin could not open or follow the session                                         |

## Terminal and log

The plugin and its tools print nothing. They report events
(`src/events.ts`), and `src/flow.ts` turns each one into milestones
(`src/lib/milestone.ts`) and log entries as it arrives. Only `arc.ts` prints
the failure box.

A run shows what a reference run shows, grouped and side by side, each group
as soon as its tool call is carried out: the declarations, each training
pair with its objects, each object's input, output, implementation and
state, the states of one execution in one table, each copy and each
synthesized pair, the groups of a test input, each group with its objects,
each test object, each drawing beside its input and output state, and the
composed drawings beside the result. The checks that a call leaves open
follow its groups in one table. One-line steps outside the groups show each
skill that the agent loads, what the agent writes, each refused call with its
error, and the model usage of each request.

The number in `Attempt <n>` counts the refused calls so far, in learning or
for that test input, and adds one. With several test inputs, each has a
`PREDICT` section of its own, and `COMPARE` shows one box for each.

`logs/<id>.log.json` is Git-ignored and is
[checkpointed](../README.md#run-logs-and-retries) from before the puzzle is
read. Another run of the same puzzle saves the earlier file under
`logs/history/<id>/`.

| Field                                                                                            | Content                                                                                                                                                                                       |
| ------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `solver`, `puzzle_id`, `started_at`, `updated_at`, `status`, `stage`                             | As in every solver's log; `stage` is the skill of the last call, and `startup`, `preview`, `opencode` or `session` before the first                                                           |
| `train`                                                                                          | The world model, and each training pair with its `instances` and its `copies`                                                                                                                 |
| `synthesized`                                                                                    | The synthesized pairs                                                                                                                                                                         |
| `calls`                                                                                          | Every call of a step tool: `number`, `tool`, `arguments`, `outcome`, the `checks` of its answer and, when it did not go through, `error`                                                      |
| `attempts`                                                                                       | The refused and the failed calls, each `REJECTED` with its `error` and, for a failure, its `exception`                                                                                        |
| `skills`                                                                                         | The skills in the order the agent loaded them                                                                                                                                                 |
| `usage`                                                                                          | Requests, prompt, completion and cached tokens, and the session's cost as OpenCode reports it                                                                                                 |
| `test_input_matrix`, `partial_matrices`, `test_instances`, `result_matrix`, `test_output_matrix` | The test input, its groups, objects, prediction and expected output; in `tests` when there are several                                                                                        |
| `session`                                                                                        | How the session ended: OpenCode's `outcome`, which is `interrupted` for a run that went on after its answer was frozen, the `requests`, the work still `open` and, for a failure, its `error` |
| `events`                                                                                         | The timeline: `usage`, `skill`, `remark`, `call`, `retry`, `tool_failed`, `ended`                                                                                                             |
| `difference`                                                                                     | The score of a completed run                                                                                                                                                                  |

A failed run has `error`, `exception` and `outcome.error` instead of a
score. Treat logs as private: they hold the expected grids.

## Layout

```text
arc.ts                    the runner: argument, log, key, run directory, exit code
opencode.json             the model, the agent `solver`, its tools and its limits
skills/<name>/SKILL.md    the eleven skills
src/app.ts                starts the host, makes the one call, scores
src/plugin.ts             the plugin: skills, tools, hooks and the method `solve`
src/skills.ts             reads a SKILL.md as an OpenCode skill
src/message.ts            the JSON document of the task
src/tools.ts              the nine tools, their queue and the repeat guard
src/steps.ts              the state of a run and the code of each step
src/events.ts             what the plugin reports
src/flow.ts               events to milestones and log entries, and the score
src/nucleoid.ts           runs code in Nucleoid and checks the states
src/augmentation.ts       copies, measurements, validation, synthesized pairs
src/usage.ts              the host's requests: chat completions and their usage
src/types.ts              grids, problem, solution, states and rules
src/lib/                  matrix, terminal, milestone, Nucleoid and run-log helpers
```

v2 holds all the code it runs and imports none from another solver. Its
helpers in `src/lib/` began as copies of the reference solver's, so a change
to another solver does not reach v2. The workspace shares the puzzles, the
instruction datasets with their loader `../dataset/dataset.ts`, the grammar,
`.env` and the Nucleoid executable.

## Differences from the reference solver

|                    | `v0`                                                      | `v2`                                                                                    |
| ------------------ | --------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| Order of the steps | Fixed in `v0/src/flow.ts`                                 | The agent's, from the skill `solve`                                                     |
| A model step       | One OpenRouter request with labelled JSON messages        | Tool calls in one conversation                                                          |
| Instructions       | None                                                      | A skill in prose for each step                                                          |
| Examples           | Chosen and projected for each step                        | Every dataset, whole, in the one message                                                |
| Orientation        | A request of its own                                      | Decided by the agent and passed in the implementation                                   |
| A failed step      | The pair or the test input starts again, two retries each | The agent corrects the call or runs an earlier step again                               |
| A failed copy      | An implementation or execution gives up the whole pair    | Only that copy is dropped, or all copies when their run fails                           |
| Checks             | A copy's drawing                                          | Also the training states, the objects' cells and the test drawings, before a prediction |
| Test inputs        | The first                                                 | All                                                                                     |
| Model settings     | `v0/src/lib/openrouter.ts`, with JSON output              | `opencode.json`, with tool calls                                                        |

## Limits

- **Prose.** The skills and the tool descriptions are instructions in
  natural language. What they change in a model's answers is not measured.
- **Order.** Nothing makes the agent follow the order of `solve`. It can
  skip synthesis, and it can stop early, which fails the run.
- **Trust.** As in the reference solver, a tool does not compare an
  implementation with the object's cells: a statement with another place or
  size than the measurements is accepted, and shows only in an output state
  that it makes wrong. The checks compare place, size and count. They do not
  see a wrong color, `kind` or `orientation` that leaves those right, objects
  that overlap, or output cells that no object has.
- **The canvas.** The output is composed on a canvas that starts as large as
  the input and grows where an object reaches past it; `FIT` crops it to
  what is drawn. With their own annotations, the datasets of `8be77c9e` and
  `fafffa47` therefore do not compose to an exact match, as in
  [v1](../v1/README.md#limits) and `v0`.
- **Cost.** Every request carries the whole conversation, which starts with
  all instruction datasets, about 240,000 characters.
- **Remarks.** What the agent writes arrives beside its tool calls, so a
  remark can show after the groups of the calls it came with.

## Verification

The repository keeps no automated ARC tests. In `arc/v2/`, use
`bun --no-env-file run typecheck` and `bun --no-env-file run lint`. The
first checks the matrix, terminal, milestone and Nucleoid helpers in
`src/lib/` and the shared dataset loader under the relaxed settings of
`tsconfig.arc.json`, then the rest of v2 under strict settings. Neither
command starts OpenCode or calls a model.

Past offline checks called no model:

- **The tools.** The annotations of all 34 datasets were played through the
  nine tools in the reference order, as an agent with their answers would,
  with each copy given its object's statement and drawing: 1,606 calls, none
  refused. A second computation, the fixed pipeline that the `v2/` of commit
  `645f5e0c` had, given the same answers, gave the same input and output
  states, the same 113 synthesized pairs and the same predictions for all 40
  test inputs. Of the 238 copies, 195 were validated and 43 dropped. 28 of
  the 30 puzzle datasets predicted their expected outputs exactly, and the
  other two are the canvas limit above. The four genesis datasets, which
  have no puzzle, ran with their last pair as the test and matched it. With
  the placement of a drawing shifted by one column, the same check failed.
  Played through again once the tools had checks, the same calls had the
  same results. Two predictions needed `override`: the rules of `017c7c7b`
  leave `volume` as it was, and those of `ed36ccf7` keep `width` and
  `height` through a quarter turn.
- **The checks.** 89 wrong attempts were made from the annotations of the 30
  puzzle datasets and played through the training steps: 39 with a rule left
  out, 43 with an object left out and 7 with an object under another kind.
  71 opened a check, as many as in v1. Before v2 had checks, it noticed
  none. The other 18 leave every place, size and count in the training pairs
  right. Of the 30 unchanged annotations, 29 opened no check there.
- **OpenCode.** Runs went end to end through the SDK, version 2.4.5,
  against a scripted stand-in for the model that made the calls of the
  puzzle's own dataset, with every outbound connection refused and
  recorded. `3aa6fb7a` came out as an exact match in 25 requests, and
  `25ff71a9`, with two test inputs, in 40. Every run had one session, and
  each of its requests one system message and one user message, the same
  throughout, with the eleven skills in the list and the nine tools and
  `skill` on offer. The document arrived whole, with all 34 datasets. Calls
  that came together were carried out in the order written. No request held
  an account name, a path outside the run directory or the key beyond its
  `Authorization` header, and none carried `x-opencode-project`.
- **Failures.** Through the same stand-in: calls that were refused and then
  corrected, a call of a tool that is not on offer, the same refused call
  three times, a Nucleoid diagnostic, a dropped copy, a session that stopped
  early, the step limit, the time limit, a step with an injected fault, a
  model request that failed once, a model that failed every request, which
  OpenCode asked eleven times, and a key that was refused. Each ended as
  described under [Bounds and failures](#bounds-and-failures). A run without
  a Nucleoid executable failed before it asked the model.
- **The frozen answer.** Through the same stand-in, agents that went on
  after their last prediction: with a step at every turn, several calls at
  once, one skill after another, a tool that is not on offer, and until the
  time ran out. Every run was completed with an exact match, at most two
  requests after that prediction. Without the freeze, three of these five
  runs used up all 300 requests, and three failed.
- **Terminal.** The output of those runs was read at 120 columns and, with a
  terminal's cursor movements applied, at 80.

No run with a real model has used the checks or the freeze yet. How well a
model solves puzzles with these skills is not measured.
