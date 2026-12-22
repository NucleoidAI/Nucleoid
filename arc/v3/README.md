# ARC v3: OpenCode skills

The v3 runner in the [ARC workspace](../README.md) follows the
[reference solver](../ref/)'s fixed sequence, like [v2](../v2/README.md), and
asks the model through OpenCode skills. Each function of the reference
pipeline that asks the model is one skill, a `SKILL.md` in
[`skills/`](skills/). For each model step the runner opens a new OpenCode
session, sends the step's JSON document with that skill attached, and takes
one JSON answer. Nucleoid, separation, validation and composition stay in
code. **One solve is many model requests**, and each can incur a charge.

## Run

Use Node.js 24.11.1 or newer, Bun and the Nucleoid executable. From the
repository root:

```powershell
cargo build
Set-Location .\arc
bun --no-env-file install --frozen-lockfile
```

Paths below are relative to `arc/v3/`. `NUCLEOID_EXECUTABLE` overrides the
default `../../target/debug/nucleoid` executable.

Set `OPENROUTER_API_KEY` in the process environment or in the optional,
Git-ignored `arc/.env` shared by the workspace. Existing process variables
take precedence. `--no-env-file` disables Bun's automatic loading only. The
runner reads only `../.env`, regardless of the working directory.

From `arc/`, this command makes **paid** calls:

```powershell
bun --no-env-file run v3 0ca9ddb6
```

In `arc/v3/`, `bun --no-env-file run start` takes the same argument. With no
argument, the runner opens `9af7a82c`. It reads `../data/training/<id>.json`
and writes `logs/<id>.log.json` in `arc/v3/`.
[Checkpointing](../README.md#run-logs-and-retries) starts before the puzzle
is read, and the log has the fields of a v2 log. The exit code is the total
cell and shape difference capped at 255; zero means an exact match.
Execution errors exit with 1. Unlike v2, the runner reads no puzzle from
stdin.

## Skills

A skill is a folder in `skills/` with a `SKILL.md` in the format that
OpenCode loads: front matter with the folder's `name` and a `description`,
then the instructions for the step. The files are written and edited by
hand. `src/skills.ts` maps each operation of `src/queries.ts` to one:

| Reference function      | Operation        | Skill                   |
| ----------------------- | ---------------- | ----------------------- |
| `learning.induce`       | `induce`         | `learning-induce`       |
| `learning.segment`      | `segment_train`  | `learning-segment`      |
| `object.orientation`    | `orientation`    | `object-orientation`    |
| `object.implementation` | `implementation` | `object-implementation` |
| `prediction.segment`    | `segment_test`   | `prediction-segment`    |
| `prediction.render`     | `render`         | `prediction-render`     |

`object-orientation` and `object-implementation` serve training objects,
synthesized copies and test objects, and `prediction-render` draws
synthesized copies and test objects, as the reference functions do.

Each skill says what its step is for, what the fields of the step's JSON
document mean, which conventions the answer follows, and that the answer is
one JSON document and nothing else. No skill names a puzzle.

## Pipeline

The steps run in the reference solver's order. v3 holds all the code it
runs and imports none from another solver: `src/flow.ts` with its queries,
Nucleoid runner, augmentation and types, and the matrix, milestone,
terminal, Nucleoid and run-log helpers in `src/lib/`. They began as copies
of [v2](../v2/README.md#control-flow)'s pipeline and of the reference
solver's helpers, so a change to another solver no longer reaches v3. The
workspace still shares the puzzles, the instruction datasets with their
loader `../dataset/dataset.ts`, the grammar and the Nucleoid executable.

| Reference function                              | Runs as                                                       | Produces                                                      |
| ----------------------------------------------- | ------------------------------------------------------------- | ------------------------------------------------------------- |
| `learning.induce`                               | `learning-induce`                                             | The class, its rules and the output canvas                    |
| `learning.segment`                              | `learning-segment`                                            | The objects of one training pair, as full-size masks          |
| `learning.encode`                               | Code, `object-orientation`, `object-implementation`           | An object's measurements, orientation and statement           |
| `learning.instantiate`                          | Code: Nucleoid                                                | The object's input state                                      |
| `object.execute`, `object.attach`               | Code: Nucleoid                                                | The output states of the pair's objects                       |
| `augmentation.synthesize`                       | Code, `object-orientation`, `object-implementation`, Nucleoid | A moved and turned copy of each object of a pair, with states |
| `prediction.render`                             | `prediction-render`                                           | The drawing of each copy                                      |
| `augmentation.validate`, `augmentation.compose` | Code                                                          | A synthesized pair of the copies whose drawings fit           |
| `prediction.separate`                           | Code                                                          | The connected groups of the test input                        |
| `prediction.segment`                            | `prediction-segment`                                          | The objects of one group, as full-size masks                  |
| `prediction.encode`                             | Code, `object-orientation`, `object-implementation`           | A test object's measurements, orientation and statement       |
| `prediction.instantiate`, `object.execute`      | Code: Nucleoid                                                | The input and output states of the test objects               |
| `prediction.render`                             | `prediction-render`                                           | The drawing of each test object                               |
| `Matrix.merge`, `Matrix.canvas`                 | Code                                                          | The prediction, on the `EXACT` or `FIT` canvas                |
| `Matrix.difference`                             | Code                                                          | The score against the expected grid                           |

Like v2, the pipeline departs from `ref` in two places. It solves every test
input in turn, where `ref` solves the first. And it checks each state that
Nucleoid returns, so a training pair is synthesized no further when the state
of a copy holds, for example, a height that is not a whole number. `ref`
draws such copies before it validates them.

Retries are as in v2. Training shares two retries across pairs, and each
sends the rejected attempts along. Each test input gets two retries for a
failed rules execution. A synthesized copy that fails is dropped without a
retry.
An answer that is not JSON, or not of the shape its step asks for, fails its
step: a training pair is tried again like any rejected attempt, a
synthesized copy or pair is dropped, and induction or a test object ends the
run.

## How a skill runs

`src/app.ts` starts one OpenCode host for the run, with a temporary home,
the model definition in `opencode.json` and the plugin of `src/skills.ts`.
It runs `solve` from `src/flow.ts` in its own process and hands it `ask` for
the model steps. For each step, `ask`

1. creates a session whose permissions deny every action, so that the model
   is offered no tool;
2. sends one message, the step's JSON document, with the step's skill
   attached;
3. waits until the session is idle, and returns the text of the answer.

No session sees another one. `Queries` in `src/queries.ts` builds each
document and validates each answer as v2's does, so both are what v2 sends
and accepts.

The plugin `nuc.arc.v3` does three things:

- It registers the six skills from `skills/`, each under the address
  `skill://<name>`. OpenCode adds a skill's base directory to its text, and
  for a skill that it loads from a folder itself, that is a path of this
  machine.
- It empties the system prompt that OpenCode puts before every session
  request: its own instructions for a coding agent, the model's name, a list
  of skills, the date, and the working directory.
- It lets a session ask the model for one answer only. After a tool call or
  an answer that was cut off, OpenCode would ask the model again in the same
  session, in words of its own. The plugin refuses that request, and the
  step fails on the answer it has.

`opencode.json` repeats v2's model: OpenRouter's `qwen/qwen4-35b-a3b` pinned
to `coreweave/bf16`, with the sampling and JSON output settings of `ref`.
Two things keep a session's request to the fields of a v2 request: the
plugin removes the output limit that OpenCode adds, and
`compatibility.supportsPromptCacheKey` is `false`, since a session would
send its ID as `prompt_cache_key`.

The host blocks provider discovery requests before they reach the network
and forwards only `/chat/completions` requests. Startup waits up to 30
seconds for the plugin and the model. The solve has a one-hour timeout.
`src/usage.ts` reads the usage from each response stream, and `src/flow.ts`
calls the milestones in `src/lib/milestone.ts` as results arrive, so the
terminal shows what a v2 run shows.

A session request carries OpenCode's session headers beside v2's: the
session's ID, the client name `sdk`, and OpenCode's `user-agent` in place of
Node's. The plugin removes one more, `x-opencode-project`, a SHA-1 hash that
OpenCode makes of the path of the run's temporary directory, so that no
request carries a value derived from a path of this machine.

## What the model reads

One skill run is one request, with one message of two parts and nothing
else. The first part is the skill:

```text
<skill_content name="learning-induce">
# Skill: learning-induce

(the instructions in skills/learning-induce/SKILL.md)

Base directory for this skill: skill://learning-induce
Relative paths in this skill (e.g., scripts/, reference/) are relative to this base directory.
Note: file list is sampled.

<skill_files>
</skill_files>
</skill_content>
```

The second part is the document, here shortened:

```text
{"control_id":"…","operation":"induce","grammar":"…","few_shot":[…],"query":{…},"json_format":{…}}
```

- **Prose that v3 writes:** the instructions of the six skills.
- **Prose that OpenCode writes:** the frame around an attached skill, as
  above. It names no file and no path of the machine.
- **JSON, as in v2:** the document, with a fresh control ID, the operation,
  the context of the step, the query and the JSON Schema of the answer.

The instruction datasets reach the model as in v2: all of them for induction
and training segmentation, projected examples for orientation and for the
implementation of training objects and copies, and the learned examples for
test segmentation, test implementation and rendering. As in `ref`, they may
include the running puzzle's annotated pairs. This is not a held-out
benchmark.

## Differences

|                 | `ref`                                      | `v2`                                      | `v3`                                       |
| --------------- | ------------------------------------------ | ----------------------------------------- | ------------------------------------------ |
| Order of steps  | Fixed in `ref/src/flow.ts`                 | Fixed in `v2/src/flow.ts`                 | Fixed in `v3/src/flow.ts`, as in v2        |
| Where it runs   | The runner's process                       | Inside the plugin call `arc4.solve`       | The runner's process                       |
| A model step    | One OpenRouter request                     | One `ctx.experimental.generate.text` call | One OpenCode session with a skill attached |
| Instructions    | None: labelled JSON in up to five messages | None: one JSON document                   | A skill in prose, then v2's JSON document  |
| Failed requests | Not repeated                               | Repeated up to three times, if never run  | Repeated by the session, up to ten times   |
| Model settings  | `ref/src/lib/openrouter.ts`                | `v2/opencode.json`                        | `v3/opencode.json`                         |
| Input           | A puzzle ID                                | A puzzle ID, or a puzzle on stdin         | A puzzle ID                                |

In OpenCode 2.4.5, a session repeats a request that the provider failed to
answer, such as a server error or a refused connection, and waits a few
seconds between tries. v2's one-shot call repeats only a request that the
provider did not run.

## Limits

- **Prose.** The skills are instructions in natural language. What they
  change in a model's answers is not measured.
- **The canvas.** With their own annotations, the datasets of `8be77c9e` and
  `fafffa47` do not compose to an exact match, as in
  [v1](../v1/README.md#limits) and `ref`.
- **Cost.** A skill adds 1,700 to 2,900 characters to every request of its
  step.

## Verification

The repository keeps no automated ARC tests. In `arc/v3/`, use
`bun --no-env-file run typecheck` and `bun --no-env-file run lint`. The
first checks the matrix, terminal, milestone and Nucleoid helpers in
`src/lib/` and the shared dataset loader under the relaxed settings of
`tsconfig.arc.json`, then the rest of v3 under strict settings. Neither
command starts OpenCode or calls a model.

Past offline checks called no model. Runs went end to end through the SDK,
version 2.4.5, against a scripted stand-in for the model that answered each
step from the puzzle's own dataset, with every other outbound connection
refused and recorded:

- **Against v2.** All 30 puzzle datasets ran with v2 and with v3. Each
  solver made 1,356 requests in all, with the same JSON documents apart from
  the control ID, and wrote the same run logs apart from times, usage and
  stack traces. 28 puzzles came out as exact matches, and the other two are
  the canvas limit above.
- **Against `ref`.** The reference solver made 1,341 requests for the same
  puzzles to the same stand-in. On 24 puzzles its model calls and v3's
  skills came in the same order. On the other six, the two departures above
  account for every call: later test inputs on five, and the drawings of
  copies on two.
- **Requests.** Every skill run was a session with one request: no system
  prompt, no tools, and one message of the skill and the document. No
  request held a path, an account name or the key beyond its `Authorization`
  header. Those runs still sent `x-opencode-project`. With the plugin
  removing it, v3 ran the 30 puzzles again: 1,356 requests without that
  header, and the same run logs apart from times, usage and stack traces.
- **Failures.** A tool call, prose or a cut-off answer in place of a
  training answer rejected the attempt, and the next one succeeded. A
  drawing of the wrong shape dropped a copy, and ended the run for a test
  object, as a tool call did for induction. A request that the provider
  refused ended the run. After a server error the session asked again, and
  the run went on. A connection that could not be made was tried eleven
  times before the run ended.
- **Own code.** The runs above imported v2's pipeline and the reference
  solver's helpers. Before and after v3 took its own copies, the 30 puzzle
  datasets ran again, with 26 runs that fail or recover: 2,126 requests,
  the same apart from the control ID and the session and trace headers,
  with the same terminal output apart from times, the same exit statuses
  and the same run logs apart from times and stack traces.

No run with a real model has been made. How well a model solves puzzles
with these skills is not measured.
