# nuc-arc-web

The website of the ARC workspace. It is one dark page that fits the window and
never scrolls as a whole. It shows every puzzle of
[`arc/data/training/`](../data/training/) and
[`arc/data/evaluation/`](../data/evaluation/), found with the
[search box](#search-and-browse) at the top, and a solver run while it goes. A
puzzle is **solved** when it has an
[instruction dataset](../README.md#instruction-datasets) in
[`arc/dataset/`](../dataset/). A run is shown in one of two modes:

- **Modern** shows the run as animated progress: its stages, its steps and the
  grids it works on. Its grids are [3D boards](#grids-in-3d) that the mouse
  turns, in a dark space of stars.
- **Terminal** shows the output of the run as the solver prints it.

The solver does not need the website. `bun start <id>` in `arc/` runs in a
terminal as before.

## Start

In `arc/`:

| Command                                    | What it does                                                                    |
| ------------------------------------------ | ------------------------------------------------------------------------------- |
| `bun run web`                              | Starts the website at **http://127.0.0.1:2720**                                 |
| `bun run web <puzzle_id>`                  | Starts it and runs the solver on that puzzle at once, a puzzle of either folder |
| `bun run web --port <number>`              | Uses another port; `0` lets the system pick one                                 |
| `bun run web [puzzle_id] <solver options>` | Passes the options on to every run, like `--reasoning`                          |

The website needs Node.js 24.11.1 or newer, no build and no package of its own
at run time: Node serves the page's TypeScript with the types stripped.
`Ctrl+C` ends the website and the run it started.

## The page

| Part                | What it shows                                                                                                   |
| ------------------- | --------------------------------------------------------------------------------------------------------------- |
| **Search box**      | At the top, in the center: the ID of the open puzzle, and the [dropdown](#search-and-browse) that finds another |
| **Puzzle**          | The open puzzle in up to three views, and the **Run** button                                                    |
| **Run**, in Modern  | The [progress of the run](#modern-mode): stages, counters, steps and the grids of the selected step             |
| **Terminal**, in it | The output of the run, with the solver's colors and boxes                                                       |

The switch at the top right changes between **Modern** and **Terminal**, also
during a run: both modes follow the same run, and each is complete when you
change to it. The browser keeps the choice. The page starts in Modern.

The views of a puzzle:

- **Pairs** draws the input and output grid of each pair: the training pairs,
  the test pairs and the [use cases](../README.md#instruction-datasets) that a
  dataset adds. Click a pair to see its objects.
- **Objects** lists a pair's instances: each one's input and output mask, its
  implementation, and the properties that its rules change.
- **World model** shows the class declaration, the declarations and the output
  canvas.

A puzzle without a dataset has only its **Pairs**, read from the puzzle file.
The other two views are disabled for it, and its facts say `no dataset`.

Only the panes and the dropdown scroll: the steps and the selected step in
Modern, the terminal, the objects, the world model and the cards. **Expand**
gives the run the whole window, and `Esc` brings the puzzle back. The address
holds the open puzzle, such as `http://127.0.0.1:2720/#4258a5f9`.

### Search and browse

The box at the top shows the ID of the open puzzle. A click on it, or `/` from
anywhere on the page, opens the dropdown:

- **Browse.** The dropdown has one card for each puzzle of the folder: its
  first input grid and its ID. A dot marks a solved puzzle. The line at the
  bottom describes the card under the pointer or the keys.
- **Search.** Type a part of an ID to keep the cards that have it. The IDs that
  start with it come first.
- **Training | Evaluation**, the switch inside the box, chooses the folder.
  Training is the default. Only a page that opens with an evaluation puzzle,
  from its address or from a run under way, starts in Evaluation. A reload
  forgets a changed folder.
- **The other folder.** While you type, the dropdown also counts the matches
  in the other folder, such as `13 in Evaluation`. A click on that count
  changes the folder. So does `Enter` when the folder of the switch has no
  match.
- **All** and **Solved** list every puzzle of the folder or only the solved
  ones.

| Key                      | What it does                                  |
| ------------------------ | --------------------------------------------- |
| `/`                      | Opens the dropdown                            |
| Arrow keys               | Move to the next card or row                  |
| `Page Up`, `Page Down`   | Move three rows                               |
| `Home`, `End`            | Move to the first or the last card            |
| `Enter`                  | Opens the marked puzzle                       |
| `Esc`, or a click beside | Closes the dropdown and keeps the open puzzle |

After you have typed, the left and right arrows, `Home` and `End` move in the
text until an up or down arrow has moved to a card.

The lists are read from the puzzle and dataset files when the page asks for
them. A dataset that [`/arc-dataset`](../README.md#arc-dataset-command) adds
marks its puzzle as solved without a restart.

### Modern mode

| Part            | What it shows                                                                                                 |
| --------------- | ------------------------------------------------------------------------------------------------------------- |
| **Stages**      | Search, Study, Learn, Predict and Compare. The stage of the newest step is lit, and the ones before are done. |
| **Counters**    | The agent's tool calls, refused calls, turns and tokens so far, and the cost of the run, the search included  |
| **Still to do** | What the workbench still asks for before a prediction can be submitted                                        |
| **Steps**       | Each tool call, refused call and remark of the agent, in order, under the turn it belongs to                  |
| **Step**        | The selected step: its grids, objects, code, output states and findings                                       |

- The stages are those of the [solver's flow](../README.md#process-flow).
  **Search** lists the related datasets with their relevance. **Compare** shows
  the expected and the predicted canvas, and whether they match exactly.
- The page opens each new step as it arrives, apart from those with nothing to
  draw, such as reading an example. Click another step, or move with the arrow
  keys, to keep one open. **Follow live** returns to the newest, and after the
  run **Show the result** does.
- A puzzle's ID in a step opens that puzzle in the Puzzle pane. The shared
  example datasets, such as `core`, belong to no puzzle and open nothing.
- A refused call shows the grids of the pair it was about, above what the
  workbench found wrong.
- The status reads `Exact match`, the number of cells that differ, `Failed` or
  `Stopped`.
- **Motion** switches the animation off and on, and the browser keeps the
  choice. It starts on, also where the system asks pages for reduced motion:
  there only the drifting background stays still.

Terminal mode keeps the look and the behavior it had before there were two
modes. It follows the end of the output until you scroll up, and **Latest**
takes you back.

### Grids in 3D

In Modern mode every grid is a board in three dimensions: the pairs of a
puzzle, the masks of its objects and the grids of a run's steps.

- **The board.** A cell of a color from `1` to `9` is a block in that color
  with darker sides, and all blocks have the same height. A cell of color `0`
  is the black ground of the board. Seen from above, a board reads like the
  flat grid.
- **Turn.** Hold the mouse button on a grid and drag. A drag sideways turns
  the boards around, and a drag up or down tilts them, from a low view near
  the ground to the view straight down. All boards turn together, so an input
  and its output keep the same view. A finger turns them with a sideways
  drag, and an up or down drag scrolls as before.
- **Reset view.** The button appears at the top while the boards are turned.
  It turns them back, and so does a double-click on a grid.
- **A click stays a click.** A click on a pair still opens its objects. Only
  a drag turns.
- **The space.** Each board lies on a lattice that fades into the dark, and
  stars lie behind the boards and behind the page. The stars turn with the
  boards, more slowly, like a distant sky.
- **Motion.** With **Motion** on, the blocks of a new grid rise, the boards
  keep turning for a moment after a quick drag, and they glide back on a
  reset. With it off, each of these happens at once.

The view lasts until the page is loaded again. Terminal mode and the cards of
the search dropdown keep the flat grids.

## Runs

**Run** starts the same command that a terminal would, in `arc/`:

```text
bun --no-env-file run agentic <puzzle_id> <solver options>
```

So a run makes the same **paid model requests**, reads the same settings and
environment file, and writes the same [run log](../README.md#run-logs-and-retries)
in `agentic/logs/`.

Every puzzle can be run, solved or not: the solver needs no dataset of the
puzzle it works on. It reads its puzzles from `data/training/`, so for a puzzle
of the evaluation folder the website adds the
[option](../agentic/README.md#run) that names that folder:

```text
bun --no-env-file run agentic <puzzle_id> --puzzles ../data/evaluation <solver options>
```

- The terminal shows the run's output as it arrives, standard error included,
  in the order it was written. The terminal that the website was started in
  shows it too.
- The website sets `FORCE_COLOR=1` for the run, which only turns the colors on.
  The output keeps the 120 columns that the solver writes when its output is
  not a terminal.
- One run goes at a time. Until it ends, **Run** is disabled.
- In Terminal mode the status shows the [exit status](../agentic/README.md):
  `Exit 0` for an exact match, otherwise the number of cells that differ, or
  `1` for a failed run.
- **Stop** ends the run and every process it started, at once. Its log keeps
  the last checkpoint with the status `running`, as after any forced stop.
- A page that opens or reconnects during a run gets the output and the steps so
  far, without animation. Those of the last run stay until the next run starts
  or the website ends.

The website shows only the runs it starts. A run that `bun start` starts in
another terminal is not shown.

### Where the progress comes from

The Modern mode does not read the terminal's text. It reads the run log,
`<puzzle_id>.log.json`, which the solver writes again after every event: each
tool call with its result, each remark, the tokens used and, at the end, the
expected and the predicted canvas.

- The website asks the solver once, when it starts, where the logs are:
  `bun --no-env-file run agentic --print-config <solver options>` answers with
  the settings, and `paths.logs` names the folder. The start of the website
  prints it as `Run records`. Restart the website after a change of that
  setting.
- It reads the log when the folder reports a change, outside Windows also once
  a second, and takes only a log that the run it started has written.
- **On Windows** a program that has the log open at the moment the solver
  replaces it makes that replacement fail. The solver goes on after a failed
  checkpoint, but a failed last write ends a finished run as failed. So there
  the website reads the log only right after the solver has written it, and
  not at all between the agent's accepted `submit` and the end of the run. The
  last steps and the comparison appear when the run has ended.
- The page knows the events and the tools of `agentic` as they are now. A
  result it does not know is shown as a step with its name only.

## Local only

- The website listens on `127.0.0.1` and answers no other host name or origin.
- It has no sign-in. Whoever can reach the port can start a paid run, so do not
  forward the port to another computer.
- It serves the files of `page/`, reads `arc/dataset/`, `arc/data/training/`,
  `arc/data/evaluation/` and the log of the run it started, and starts the
  solver for a puzzle of one of the two folders. It reads no environment file.
- Both modes show the expected grids when a run is scored, and the Puzzle pane
  shows each test pair's output. Treat the page like a
  [run log](../README.md#run-logs-and-retries): as private.

## Parts

| Path              | Part                                                                     |
| ----------------- | ------------------------------------------------------------------------ |
| `server.ts`       | The command: reads the options and starts the site                       |
| `src/catalog.ts`  | Reads the two puzzle folders and the datasets: the lists and each puzzle |
| `src/runner.ts`   | Starts and stops a run, keeps its output and steps, reports both         |
| `src/relay.ts`    | Runs the solver with standard output and standard error on one pipe      |
| `src/follower.ts` | Reads the run log as the solver writes it                                |
| `src/journal.ts`  | Turns a run log into the summary and the steps that the page shows       |
| `src/shapes.ts`   | The checks of a grid and of other data read from a file                  |
| `src/site.ts`     | The HTTP server: the page, the data and the events                       |
| `src/assets.ts`   | Serves the files of `page/`, TypeScript with its types stripped          |
| `src/model.ts`    | The types of the data that the server and the page exchange              |
| `page/`           | The page: its markup, its two style sheets and its TypeScript, as below  |

| File in `page/`                                    | Part                                                         |
| -------------------------------------------------- | ------------------------------------------------------------ |
| `index.html`, `style.css`                          | The markup, and the style of the page and of Terminal mode   |
| `modern.css`                                       | The look and the animation of Modern mode, and the switch    |
| `mode.ts`                                          | Sets the stored mode and motion before the page is drawn     |
| `app.ts`                                           | Connects the panes, the switches, the buttons and the events |
| `finder.ts`, `puzzle.ts`                           | The search box with its dropdown, and the Puzzle pane        |
| `terminal.ts`, `ansi.ts`, `cells.ts`, `palette.ts` | The terminal: escape sequences, cell widths and colors       |
| `progress.ts`                                      | Modern mode: the stages, counters, steps and selected step   |
| `story.ts`                                         | Names each step and puts it in its stage                     |
| `detail.ts`                                        | Draws the selected step                                      |
| `motion.ts`, `icons.ts`                            | The counting numbers, the Motion switch's state, the icons   |
| `parts.ts`, `grids.ts`, `code.ts`                  | What the panes share: elements, grids and highlighted code   |
| `orbit.ts`, `solid.ts`, `camera.ts`, `stars.ts`    | The 3D boards: view and mouse, drawing, camera and stars     |

| Request                         | Answer                                                                                                                               |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `GET /api/puzzles?set=<folder>` | Each puzzle of `training`, the default, or `evaluation`: its ID, its numbers of pairs, its first input grid and whether it is solved |
| `GET /api/puzzles/<id>`         | One puzzle of either folder: its folder, its pairs and, when it has a dataset, its world model and each pair's objects               |
| `GET /api/run`                  | The state of the current or last run                                                                                                 |
| `GET /api/events`               | The run as server-sent events: `reset`, `output`, `trace`, `step`, `state`                                                           |
| `POST /api/run`                 | Starts a run of `{"puzzle_id": "<id>"}`, a puzzle of either folder; `409` while one is going                                         |
| `POST /api/run/stop`            | Stops the run                                                                                                                        |

`trace` carries the summary of the run log each time it was read, and `step`
one tool call, refused call, remark or turn. A refused request answers with
JSON: `{"error": "<code>", "message": "<text>"}`.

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

The page's own code draws the 3D boards on canvases, with no package.
`solid.ts` draws every line with a stroke of its own and every face as a shape
of four corners, and the top faces of neighboring blocks overlap by a pixel,
which hides the seam between two faces that are drawn one after the other. A
path of many separate parts is much slower in Chromium at a high pixel
density: drawn that way, ten large boards turned at about 15 frames a second
instead of 60. Around a board whose cells are smaller than 9 pixels the
lattice has wider meshes, which keeps such a page at a few thousand lines a
frame.

The terminal measures its characters and rows on the page, also while Modern
mode hides it. So it stays laid out there, hidden with `visibility`, and no
element around it may be scaled, by an animation either: a scaled terminal
measures every character as too wide.
