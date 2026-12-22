# ARC4: ARC as an OpenCode plugin

The runner sends one puzzle to `arc4.solve` and gets one prediction per test
input. The plugin runs the fixed sequence from `arc`, not an agent-directed
tool loop. **One solve is not one model request.** Each generation below uses
OpenCode's `ctx.experimental.generate.text` and can incur a charge.

## Run

Use Node.js 24.11.1 or newer, Bun and the Nucleoid executable. From the
repository root:

```powershell
cargo build
Push-Location .\arc
bun --no-env-file install --frozen-lockfile
Pop-Location
Set-Location .\arc4
bun --no-env-file install --frozen-lockfile
```

`arc` supplies the terminal and its dependencies, matrix operations, Nucleoid
process helper, grammar, examples and puzzles. `NUCLEOID_EXECUTABLE` overrides
the default `target\debug\nucleoid` executable.

Set `OPENROUTER_API_KEY` in the process environment or in the optional,
Git-ignored `arc4\.env` next to `arc.ts`. Existing process variables take
precedence. `--no-env-file` disables Bun's automatic loading only. The runner
still loads that file if present, regardless of the working directory.

These commands make **paid** calls:

```powershell
bun --no-env-file run start 0ca9ddb6
Get-Content -Raw .\puzzle.json | bun --no-env-file run start -
```

With no argument, the runner opens `9af7a82c`. A puzzle ID reads
`..\arc\data\training\<id>.json` and writes `logs\<id>.log.json` here.
`-` reads one ARC puzzle from stdin and prints the prediction as the last
JSON line after the terminal display, without writing a log.

## Plugin boundary

`src/plugin.ts` exports the OpenCode plugin and its typed RPC definition
`arc`. In a host configured as in `src/app.ts`, the whole solve is:

```ts
const { test } = await host
  .rpc(arc)
  .solve({ train, test: inputs.map((input) => ({ input })) }, { location });
```

`train` contains `{ input, output }` pairs. Each grid is a rectangular array
of rows of integers from 0 to 9. The RPC rejects test labels. It returns
`{ test: [{ output }, ...] }` in input order. The runner keeps expected grids
outside OpenCode and compares them only after all predictions have returned.
For labelled puzzles, the exit code is the total cell and shape difference
capped at 255; zero means an exact match. Unlabelled predictions are not
scored. Execution errors exit with 1.

## Control flow

```mermaid
flowchart TD
    A["arc.ts: read puzzle by ID or stdin, load optional .env"] --> Key{"OPENROUTER_API_KEY nonempty?"}
    Key -->|yes| B["src/app.ts: preview inputs, start isolated OpenCode"]
    B --> C["src/plugin.ts: one arc4.solve with train and test inputs"]
    subgraph Plugin["OpenCode plugin: src/flow.ts"]
        C --> D["src/queries.ts: induce class, rules and canvas once"]
        D --> E["Segment a training pair into full-size masks"]
        E --> F["Orient and encode each object, instantiate in src/nucleoid.ts"]
        F --> G["Execute rules on the pair"]
        G -->|next pair| E
        E & F & G -->|failure| H{"Training retries left?"}
        H -->|yes, send rejected attempts| E
        G -->|all learned| I["src/augmentation.ts: move and rotate copies, encode and execute"]
        I --> J["Render copies and validate position, size and volume"]
        J --> K["Merge valid copies, skip failed copies or pairs"]
        K --> L["Separate test input only, then segment each group"]
        L --> M["Orient, encode and instantiate each test object"]
        M --> N["Execute rules on the test objects"]
        N -->|failure| O{"Test retries left?"}
        O -->|yes, send rejected attempts| L
        N -->|success| P["Render each object, place, merge and apply EXACT or FIT"]
        P -->|another input| L
    end
    P -->|predictions| Q["src/app.ts: compare if labelled, save ID run log and return"]
    Key & H & O -->|no| R["arc.ts: failure box and exit 1"]
    D & L & M & P -->|failure| R
```

After reading the puzzle, `arc.ts` calls Node's `process.loadEnvFile` if
`arc4/.env` exists. A missing or empty key stops the run with
`OPENROUTER_API_KEY is required`. Otherwise the runner isolates the
environment before importing `src/app.ts`.

Training shares two retries across pairs. Each test input gets two retries
only for a failed rules execution. Synthesis moves each object one cell
right and down, rotates it 90 degrees clockwise and drops failed copies
without retrying. Test separation uses eight-way adjacency regardless of
color. Drawings are cropped, placed at the computed coordinates, then merged
in order with zero transparent. `FIT` crops the merged grid; `EXACT` retains
its canvas. Placements exceeding 1,000 rows or columns are refused before
padding.

`src/flow.ts` calls the original `arc` milestones as results arrive, including
grouped grids, implementations, states, usage, retries and comparisons.
`src/usage.ts` observes the SDK's response stream without a second request.
`opencode.json` pins OpenRouter's `qwen/qwen4-35b-a3b` to `venice/fp8` with
the same sampling and JSON output settings as `arc`. The host uses a temporary
home and the local model definition. It blocks provider discovery requests
before they reach the network and forwards only `/chat/completions` requests.
Startup waits up to 30 seconds for the plugin and model. The solve has a
one-hour timeout.

Each generation receives one JSON document with a fresh control ID, operation,
stage-specific context, query and response schema. The plugin uses all
instruction datasets for induction and training segmentation, projected
examples for orientation and non-test implementation, and the learned
examples for test segmentation, test implementation and rendering. As in
`arc`, the instruction datasets may already include the running puzzle's
annotated pairs. This is not a held-out benchmark.

## Offline development

`bun --no-env-file run typecheck` checks the shared helpers under their own
TypeScript settings and ARC4 under strict settings. `bun --no-env-file run lint`
checks ESLint and Prettier. Neither command starts OpenCode or calls a model.
