# nuc-arc-web

The website of the ARC workspace. It is one dark page that fits the window and
never scrolls as a whole. It shows the puzzles of the
[instruction datasets](../README.md#instruction-datasets) in
[`arc/dataset/`](../dataset/), the solved puzzles, and the terminal of a solver
run while the run prints.

The solver does not need the website. `bun start <id>` in `arc/` runs in a
terminal as before.

## Start

In `arc/`:

| Command                                    | What it does                                           |
| ------------------------------------------ | ------------------------------------------------------ |
| `bun run web`                              | Starts the website at **http://127.0.0.1:2720**        |
| `bun run web <puzzle_id>`                  | Starts it and runs the solver on that puzzle at once   |
| `bun run web --port <number>`              | Uses another port; `0` lets the system pick one        |
| `bun run web [puzzle_id] <solver options>` | Passes the options on to every run, like `--reasoning` |

The website needs Node.js 24.11.1 or newer, no build and no package of its own
at run time: Node serves the page's TypeScript with the types stripped.
`Ctrl+C` ends the website and the run it started.

## The page

| Pane               | What it shows                                                                                         |
| ------------------ | ----------------------------------------------------------------------------------------------------- |
| **Solved puzzles** | One tile for each dataset, drawn from its first input grid. Filter them by ID, or use the arrow keys. |
| **Puzzle**         | The selected puzzle in three views, and the **Run** button                                            |
| **Terminal**       | The output of the run, with the solver's colors and boxes                                             |

The views of a puzzle:

- **Pairs** draws the input and output grid of each pair: the training pairs,
  the test pairs and the [use cases](../README.md#instruction-datasets) that a
  dataset adds. Click a pair to see its objects.
- **Objects** lists a pair's instances: each one's input and output mask, its
  implementation, and the properties that its rules change.
- **World model** shows the class declaration, the declarations and the output
  canvas.

Only the panes scroll: the terminal, the objects and the world model. The
terminal follows the end of the output until you scroll up, and **Latest**
takes you back. **Expand** gives the terminal the whole window, and `Esc`
brings the puzzles back. The address holds the selected puzzle, such as
`http://127.0.0.1:2720/#4258a5f9`.

The list is read from the dataset files when the page asks for it. A dataset
that [`/arc-dataset`](../README.md#arc-dataset-command) adds appears without a
restart.

## Runs

**Run** starts the same command that a terminal would, in `arc/`:

```text
bun --no-env-file run agentic <puzzle_id> <solver options>
```

So a run makes the same **paid model requests**, reads the same settings and
environment file, and writes the same [run log](../README.md#run-logs-and-retries)
in `agentic/logs/`.

- The terminal pane shows the run's output as it arrives, standard error
  included, in the order it was written. The terminal that the website was
  started in shows it too.
- The website sets `FORCE_COLOR=1` for the run, which only turns the colors on.
  The output keeps the 120 columns that the solver writes when its output is
  not a terminal.
- One run goes at a time. Until it ends, **Run** is disabled.
- The status shows the [exit status](../agentic/README.md): `Exit 0` for an
  exact match, otherwise the number of cells that differ, or `1` for a failed
  run.
- **Stop** ends the run and every process it started, at once. Its log keeps
  the last checkpoint with the status `running`, as after any forced stop.
- A page that opens or reconnects during a run gets the output so far. The
  output of the last run stays until the next run starts or the website ends.

The website shows only the runs it starts. A run that `bun start` starts in
another terminal is not shown.

## Local only

- The website listens on `127.0.0.1` and answers no other host name or origin.
- It has no sign-in. Whoever can reach the port can start a paid run, so do not
  forward the port to another computer.
- It serves the files of `page/`, reads `arc/dataset/` and
  `arc/data/training/`, and starts the solver for a puzzle that has a dataset.
  It reads no environment file.
- The terminal shows the expected grids when a run is scored. Treat the page
  like a [run log](../README.md#run-logs-and-retries): as private.

## Parts

| Path             | Part                                                                |
| ---------------- | ------------------------------------------------------------------- |
| `server.ts`      | The command: reads the options and starts the site                  |
| `src/catalog.ts` | Reads the datasets: the list of puzzles and each puzzle's pairs     |
| `src/runner.ts`  | Starts and stops a run, keeps its output and reports it as events   |
| `src/relay.ts`   | Runs the solver with standard output and standard error on one pipe |
| `src/site.ts`    | The HTTP server: the page, the data and the events                  |
| `src/assets.ts`  | Serves the files of `page/`, TypeScript with its types stripped     |
| `src/model.ts`   | The types of the data that the server and the page exchange         |
| `page/`          | The page: its markup, style and TypeScript, one file for each pane  |

| Request                 | Answer                                                            |
| ----------------------- | ----------------------------------------------------------------- |
| `GET /api/puzzles`      | Each solved puzzle's ID, number of pairs and first input grid     |
| `GET /api/puzzles/<id>` | One dataset: its world model, and each pair with its objects      |
| `GET /api/run`          | The state of the current or last run                              |
| `GET /api/events`       | The run as server-sent events: `reset`, `output` and `state`      |
| `POST /api/run`         | Starts a run of `{"puzzle_id": "<id>"}`; `409` while one is going |
| `POST /api/run/stop`    | Stops the run                                                     |

A refused request answers with JSON: `{"error": "<code>", "message": "<text>"}`.

## Development

The package is a member of the Bun workspace in `arc/`, so the checks there
cover it:

```powershell
bun --no-env-file run typecheck
bun --no-env-file run lint
```

`typecheck` checks the server and the page, each with its own `tsconfig.json`.
The page's TypeScript uses only syntax that Node can strip, which
`erasableSyntaxOnly` enforces. Like the rest of `arc/`, the website has no
automated tests.
