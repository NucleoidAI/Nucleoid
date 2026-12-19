# nuc-arc2

A typed, modular refactor of the ARC solver in [`../arc`](../arc). It runs the
same pipeline: learn a Nucleoid world model from a puzzle's training pairs,
apply it to the test input, and compare the result with the expected output.

With the default configuration it behaves as `arc/` does: the same prompts,
the same Nucleoid programs, the same terminal output and the same run log.
What changed is the shape of the code:

- **Typed.** Strict TypeScript throughout, a typed domain model, and schemas
  that check every value that crosses into the solver.
- **Modular.** Every step of the pipeline is an interface with a registry of
  implementations. The configuration names the one to use.
- **Decorators.** Retries, recovery, caching, timing, error translation and
  registration are standard (TC39) decorators.

## Run

```sh
bun install
cargo build                       # in the repository root: target/debug/nucleoid
bun start 3aa6fb7a                # solve one puzzle
```

| Command                                                           | What it does                                                |
| ----------------------------------------------------------------- | ----------------------------------------------------------- |
| `bun start [puzzle_id] [--config <file>] [--only-puzzle-dataset]` | Solves one puzzle; without an ID, the configured one        |
| `bun start --print-config`                                        | Prints the resolved configuration and exits                 |
| `bun run batch [puzzle_id ...] [--config <file>]`                 | Solves several puzzles side by side, one process each       |
| `bun run dataset:pdf [--config <file>] [--output <file>]`         | Writes the PDF catalog of the instruction datasets          |
| `bun run typecheck` · `bun run lint` · `bun run format`           | `tsc --noEmit` · ESLint and Prettier check · Prettier write |

`bun start` exits with the number of cells in which the result differs from
the expected output, at most 255, so `0` is an exact match. A run that fails
prints a failure box and exits with `1`. A batch exits with `0` when every
puzzle is an exact match, and keeps each solver's output under
`logs/batch-<time>-<id>/`.

### Environment

| Variable              | Meaning                                                                               |
| --------------------- | ------------------------------------------------------------------------------------- |
| `OPENROUTER_API_KEY`  | Required for model calls. Read from the environment, or from the files in `paths.env` |
| `NUCLEOID_EXECUTABLE` | The Nucleoid executable to run, instead of the configured one                         |
| `DOTENV_CONFIG_PATH`  | One environment file to read instead of the files in `paths.env`                      |

A variable that is already set is never overridden by a file.

### Shared data

`arc2` does not copy the puzzles, the instruction datasets or their grammar.
It reads them from `../arc` through the `paths` settings, so both projects
see the same data. It writes only inside its own directory: run logs to
`logs/` and the catalog to `dataset.pdf`, both ignored by Git. The catalog is
byte-identical to `../arc/dataset.pdf`, which stays the tracked copy.

## Layout

```
arc.ts                 entry point: one puzzle
batch.ts               entry point: several puzzles
arc.config.json        every setting with its default value
src/
  app.ts               composition root: builds a Flow from a configuration
  builtins.ts          imports every built-in implementation
  flow.ts              the pipeline; the only module that calls milestones
  attempts.ts          the attempt budget a phase shares
  batch.ts             the batch runner
  config/              configuration schema, loader, environment files
  core/                registry, validation, errors, decorators
  domain/              grids, the typed records of a run, their schemas
  data/                puzzle files and instruction datasets
  llm/                 prompt assembly, the model interface, the OpenRouter client
  nucleoid/            the runtime interface, the process runner, program composition
  stages/              the stage interfaces and their implementations
  reporting/           the milestone interface, the terminal reporter, the run log
  catalog/             the PDF catalog of the instruction datasets
```

The stages display nothing. They return data, and `flow.ts` calls each
milestone just before or after the step it marks. The only other callers are
the model client, for each call's usage line and prompt-cache alert, and the
entry point, for the failure box.

## Configuration

`arc.config.json` holds every setting with its default value. The file is
optional and so is every key in it: a setting that is left out takes its
default. `--config <file>` reads another file. An unknown key, an unknown
implementation name or a wrong option is an error before anything runs.

A component is selected by name, or by name with options:

```json
{
  "prediction": {
    "separator": "whole"
  },
  "augmentation": {
    "synthesizer": {
      "use": "transform",
      "options": {
        "routines": [{ "x": 1, "y": 1, "rotation": 90 }, { "rotation": 180 }]
      }
    }
  }
}
```

### Components

| Setting                    | Step                                              | Implementations                 | Options                             |
| -------------------------- | ------------------------------------------------- | ------------------------------- | ----------------------------------- |
| `reporter`                 | Shows the run                                     | `terminal`                      |                                     |
| `nucleoid`                 | Runs Nucleoid programs                            | `process`                       | `executable`                        |
| `model`                    | Answers prompts                                   | `openrouter`                    | See [the model](#the-model)         |
| `learning.inducer`         | Infers the class, its rules and the output canvas | `llm`                           |                                     |
| `learning.segmenter`       | Splits a training pair into objects               | `llm`                           |                                     |
| `encoding.orienter`        | Tells which way an object points                  | `llm`                           |                                     |
| `encoding.implementer`     | Writes the statement that constructs an object    | `llm`                           |                                     |
| `augmentation.synthesizer` | Derives further training pairs                    | `transform`, `none`             | `routines` (for `transform`)        |
| `prediction.separator`     | Separates the test input into groups of cells     | `connected_components`, `whole` | `connectivity`, `same_color`, `gap` |
| `prediction.segmenter`     | Splits the groups into objects                    | `llm`                           |                                     |
| `prediction.renderer`      | Draws an object as its output state describes it  | `llm`                           |                                     |

### Other settings

| Setting               | Default                   | Meaning                                                                        |
| --------------------- | ------------------------- | ------------------------------------------------------------------------------ |
| `puzzle_id`           | `9af7a82c`                | The puzzle a run without a puzzle ID solves                                    |
| `paths.puzzles`       | `../arc/data/training`    | The ARC puzzles, one `<puzzle_id>.json` each                                   |
| `paths.datasets`      | `../arc/src/dataset`      | The instruction datasets that prompts show as few-shot examples                |
| `paths.grammar`       | `../arc/arc.ebnf`         | The grammar of the Nucleoid code in the datasets                               |
| `paths.logs`          | `logs`                    | Where each run writes `<puzzle_id>.log.json`                                   |
| `paths.catalog`       | `dataset.pdf`             | The PDF that `dataset:pdf` writes                                              |
| `paths.env`           | `[".env", "../arc/.env"]` | Environment files, read in order                                               |
| `few_shot.scope`      | `all`                     | `all` datasets, or `puzzle`: the genesis datasets and the running puzzle's own |
| `learning.attempts`   | `3`                       | How many segmentations all training pairs may take together                    |
| `prediction.attempts` | `3`                       | How many segmentations the test input may take                                 |
| `batch.puzzles`       | Six puzzles               | The puzzles a batch without puzzle IDs solves                                  |
| `batch.concurrency`   | `6`                       | How many puzzles a batch solves at once                                        |

Paths start from the project directory. `--only-puzzle-dataset` is the
command-line form of `few_shot.scope: "puzzle"`.

### The model

The `openrouter` model takes `model`, `temperature`, `top_p`, `top_k`,
`seed`, `frequency_penalty`, `presence_penalty`, `reasoning`, `providers`,
`allow_fallbacks` and `attempts`. The defaults pin one model and one provider
for repeatable answers.

`attempts` is how many requests one generation may take. Only failures that
another request may not repeat are sent again: a dropped connection, a
timeout, a rate limit or a 5XX response. The default, `1`, sends each request
once, as `arc/` does.

## Decorators

The decorators are in `src/core/decorators/`. They are standard decorators,
so `experimentalDecorators` stays off, and they run under `tsx`, `tsc` and
Bun alike. A decorated class uses TypeScript's `private`, not `#private`
fields: Bun 1.4 fails on some uses of those in a decorated class.

| Decorator                            | Used on                                                            | Effect                                                                                         |
| ------------------------------------ | ------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------- |
| `@<registry>.register(name, schema)` | Every implementation class                                         | Registers the class under the name a configuration selects, with the schema of its options     |
| `@retry`                             | `Flow.learnPair`, `Flow.predictObjects`                            | Runs a rejected attempt again within the phase's shared budget, after recording and showing it |
| `@retry`                             | `OpenRouterModel.complete`                                         | Sends a request again after a transient failure, up to `attempts`                              |
| `@recover`                           | `Flow.synthesizePair`, `Flow.renderSynthesized`                    | Turns a failure into an alert and lets the run continue                                        |
| `@rethrow`                           | `OpenRouterModel.send`                                             | Translates SDK errors into `ModelError` and `TransientModelError`                              |
| `@memoize`                           | `DatasetDirectory.files`, `Assistant.fewShot`, `Assistant.grammar` | Reads the datasets and the grammar once per run                                                |
| `@timed`                             | `Flow.solve`                                                       | Reports the elapsed time with the summary                                                      |

`unretryable` carries an error out of a retried method without another
attempt. The prediction uses it where a failure ends the run instead of
rejecting the attempt.

## Add an algorithm

An algorithm is a class that implements its step's interface in
`src/stages/contracts.ts` and registers itself. For example, a separator
that makes one group per color:

```ts
// src/stages/prediction/color-groups.ts
import * as z from "zod";
import type { Grid, ReadonlyGrid } from "../../domain/matrix.ts";
import {
  separators,
  type Separator,
  type StageServices,
} from "../contracts.ts";

const Options = z.strictObject({
  /** The color that belongs to no group. */
  background: z.int().min(0).max(9).default(0),
});

type Options = z.infer<typeof Options>;

/** One group per color, whether its cells touch or not. */
@separators.register("colors", Options)
export class ColorGroups implements Separator {
  constructor(
    _services: StageServices,
    private readonly options: Options,
  ) {}

  separate(matrix: ReadonlyGrid): Grid[] {
    const colors = new Set<number>(matrix.flat());
    colors.delete(this.options.background);
    return [...colors]
      .sort((a, b) => a - b)
      .map((color) =>
        matrix.map((row) => row.map((cell) => (cell === color ? cell : 0))),
      );
  }
}
```

Then:

1. Import the module in `src/builtins.ts`, which registers the class.
2. Select it: `"separator": { "use": "colors", "options": { "background": 0 } }`.

The same steps add a language model (`models` in `src/llm/model.ts`), a
Nucleoid runtime (`runtimes` in `src/nucleoid/runtime.ts`) or a reporter
(`reporters` in `src/reporting/milestones.ts`). Every implementation receives
the services its kind may use and its own validated options. A new step in
the pipeline is a new interface and registry in `contracts.ts`, a setting in
`src/config/schema.ts`, and a call in `flow.ts`.

## Validation and errors

`src/core/validation.ts` checks data at the three places it enters:

| Function  | Checks                                              | A failure is                                                                  |
| --------- | --------------------------------------------------- | ----------------------------------------------------------------------------- |
| `conform` | Model responses and Nucleoid results                | `InvalidDataError`: one JSON document of an error code, issue codes and paths |
| `verify`  | Puzzle files and instruction datasets               | An error that names the file and lists every problem                          |
| `parse`   | The configuration and each implementation's options | `ConfigError`, likewise                                                       |

A rejected attempt's error message goes back to the model with the next
segmentation prompt, which is why `InvalidDataError` is JSON codes and field
paths and not prose.

The other error classes are `NucleoidError`, `ModelError` and its subclass
`TransientModelError`.

## Differences from `arc/`

- A malformed model answer or Nucleoid result is rejected where it arrives,
  with a coded error. `arc/` let some of them through: an empty
  implementation or an unknown `output_canvas`, for example, failed the run
  much later. Where such an answer falls inside an attempt, `arc2` rejects
  the attempt and tries again.
- The datasets and the grammar are read once per run, not once per prompt.
- `--only-puzzle-dataset` takes effect. `arc/` parses the flag and ignores it.
- The Nucleoid executable is found from the project directory, or from
  `NUCLEOID_EXECUTABLE`.
- `none` (synthesizer), `whole` (separator) and the model's `attempts` are new.
- `run-puzzles.ps1` became `bun run batch`, which takes its puzzles from the
  command line or the configuration and does not need PowerShell.

The prompts are those of `arc/`, byte for byte, including their layout. A
change to their text changes what the model answers, so it needs a measured
run of its own.

## Verification

This project has no automated tests, by the repository's ARC policy. Check a
change with `bun run typecheck` and `bun run lint`, and by inspecting a run.
