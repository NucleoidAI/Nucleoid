# ARC-NUC-bbc9ae5d -- Grow the Bar into a Staircase

Progress record for ARC training puzzle `bbc9ae5d`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/bbc9ae5d.json`](../data/training/bbc9ae5d.json) |
| Instruction dataset | [`dataset.bbc9ae5d.json`](../dataset/dataset.bbc9ae5d.json): the puzzle's 5 original training pairs and its test pair, 6 bar instances, one per pair; the rules turn the bar into a staircase with half as many rows as the grid has columns; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the integer range of [NUC 148](../../docs/nuc-0148.md), the noun queries `min of`, `max of`, and `sum of` of [NUC 75](../../docs/nuc-0075.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); the dataset holds no quote, and no quote-free NUC was started for the others, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes their bare spellings |
| Solver changes | None applied; describing several training pairs in one call is suggested, and so is, as in the record of [`bd4472b8`](ARC-NUC-bd4472b8.md), that a practice pair counts only with something to draw |
| Solver runs | 11 local runs of `agentic` on 30-Dec-2026 (UTC): the scored run and ten further runs, all exact matches |
| Updated | 30-Dec-2026 |

## Puzzle

Each training input is a single row of 6, 8, or 10 cells with a bar of one to
four cells at its left end. The output has the same width and half as many rows
as columns. The bar stays in the first row, and each further row is one cell
longer than the one above. So the bar comes down as a staircase.

`/arc-dataset` chose this puzzle by default, among the 311 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 50, and its training matrices have 172
cells in all.

## Gestalt overview

- **Whole grid.** An input is one row, colored at the left and empty at the
  right. An output is a grid with a colored staircase in the lower left and
  nothing in the upper right.
- **Figures.** One bar, and nothing else.
- **Relations.** The bar touches the left edge. Only the width of the grid says
  how many rows the output has. The length and the color of the bar do not
  matter for that.
- **Change.** The bar keeps its place and its color, and repeats downward, one
  cell longer in each row.
- **World model.** One object per grid, the whole bar, which grows into the
  whole staircase. This big-picture model was the start, and it was enough.
  Nothing finer is needed.

## Dataset

The dataset holds the five original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and nothing else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l3058 if $Object.height@first is 1 and $Object.volume@first is $Object.width@first else unknown

if $Object.kind is l3058:
    $Object.height is canvas_width / 2
    $Object.row_widths is (0..<$Object.height).map(row => min of [$Object.width@first + row, canvas_width - $Object.x])
    $Object.width is max of $Object.row_widths
    $Object.orientation is 0
    $Object.volume is sum of $Object.row_widths

if $Object.kind is unknown:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l3058` is one unbroken row. Anything else stays `unknown`, has no
  volume, and is not drawn.
- **Rows.** `row_widths` lists how many cells each row has, from the top down.
  A staircase is no rectangle, so a box and a number of cells do not settle it:
  7,744 figures share those of the second output.
- **Box and volume.** Both follow from the list. So they stay right where a row
  would pass the right edge and ends there.
- **Validation.** The dataset has no validation rule. The rules give every bar
  in one row a valid state.
- **Quotes.** None.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Of 2,377 formulas for the number of rows that the worker tried, only half the
number of columns fits all five pairs. Of 599,004 ways to draw the rows, six
give all five outputs. They differ only in what no pair shows:

- **A row that would pass the right edge.** It could end there, end the
  staircase, or widen the grid. The rules end it at the edge, so the output is
  always as wide as the input.
- **The left end.** It could move outward too, past the edge of the grid. The
  rules keep it.

Two more cases never appear. A bar that begins further right keeps its first
column in every row. An odd number of columns has no whole half, and Nucleoid
refuses the range with an error.

### What the worker compared

| Formulation | Result |
| --- | --- |
| The width of each row as a list, with box and volume from it | taken |
| Box and volume alone | one statement less, but the state does not say which cells are drawn |
| The list without the limit at the right edge | shorter, but it widens the grid as soon as a row passes the edge |
| One cell more per row as a number, without a list | a reader has to work out the rows, and the volume is wrong where a row ends at the edge |
| The last column of each row as a list | longer, and it says the same |
| Without the orientation | the state keeps the angle of the bar, 90, in three of five pairs |

### What the rules do with other input

The worker tried 454 descriptions with one thing wrong. 131 of them still give
the right output. The other 323 draw nothing or something wrong, or cannot be
drawn. The solver would notice 308 of these when it measures the objects. The
last 15 leave out the width, the height, or the volume.

All 11 ways to divide a training bar into unbroken parts give the right output,
because the rows of the parts together fill those of the whole bar.

The solver's practice copies turn a bar by a quarter. The bars of two or more
cells then stand upright, stay `unknown`, and are not drawn. Only the single
cells of the second and the fifth pair have something to draw.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff. All orders of the three rules and the
object give the same states, 144 of 144.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 6 input states and all 6 output states come out again, and so do the
stored input and output states of all 94 datasets, 974 of 974 each. No hint was
given.

The volume rule is the first in the datasets that uses `sum of`, so the round
added `sum` to the nouns of the [dataset grammar](../arc.ebnf). With it, all
1,334 programs of the 94 datasets derive from the grammar, and each of its 112
narrowings refuses at least one of them.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 90th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `496994bd`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 30-Dec-2026 12:15 | 0 | 0, an exact match | 87.9s | 21 | 272,915 and 2,200 | $0.0062 |
| `further1` | 30-Dec-2026 12:17 | 0 | 0, an exact match | 72.9s | 21, 1 refused | 275,416 and 2,955 | $0.0076 |
| `further2` | 30-Dec-2026 12:18 | 0 | 0, an exact match | 76.0s | 20 | 306,244 and 3,030 | $0.0038 |
| `further3` | 30-Dec-2026 12:19 | 0 | 0, an exact match | 80.0s | 18, 1 refused | 215,349 and 2,792 | $0.0053 |
| `further4` | 30-Dec-2026 12:20 | 0 | 0, an exact match | 90.6s | 20, 1 refused | 259,890 and 3,348 | $0.0070 |
| `further5` | 30-Dec-2026 12:21 | 0 | 0, an exact match | 85.8s | 22, 2 refused | 295,606 and 3,071 | $0.0056 |
| `further6` | 30-Dec-2026 12:22 | 0 | 0, an exact match | 106.9s | 21, 1 refused | 275,635 and 2,979 | $0.0041 |
| `further7` | 30-Dec-2026 12:23 | 0 | 0, an exact match | 82.6s | 22, 1 refused | 293,853 and 2,364 | $0.0052 |
| `further8` | 30-Dec-2026 12:24 | 0 | 0, an exact match | 91.3s | 18 | 191,024 and 2,012 | $0.0049 |
| `further9` | 30-Dec-2026 12:25 | 0 | 0, an exact match | 79.5s | 18 | 210,143 and 2,013 | $0.0037 |
| `further10` | 30-Dec-2026 12:26 | 0 | 0, an exact match | 78.2s | 22, 1 refused | 299,402 and 3,020 | $0.0046 |

Each run was
`bun --no-env-file run agentic bbc9ae5d --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `317b6d83` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**All eleven runs drew the test output right.** They took over this dataset's
rules unchanged, apart from the name of the kind, which the solver renames in
its examples.

**Six runs also practiced, and all six staircases are right.** Each run first
took the copy of the first pair, which stands upright, so there was nothing to
draw. The workbench counted that pair as passed and opened the test. Six runs
still went on to the copy of the second pair, a single cell, and drew its
staircase of four rows. The other five went on to the test without a practice
drawing.

The workbench refused 8 of 223 calls. In six of them the agent sent the objects
of all training pairs at once. The other two repeated a step.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **A practice pair with nothing to draw counts.** It opened the test here in
  all eleven runs, and five of them drew no practice copy at all.
  - Suggested, not applied, as in the record of
    [`bd4472b8`](ARC-NUC-bd4472b8.md): in
    `arc/agentic/src/workbench/progress.ts`, let a practice pair count only when
    at least one of its copies has something to draw. Here the workbench would
    have asked for the next pair. In the 308 runs of this command so far that
    reached the model, 23 went on to the test this way while another pair was
    left.
- **Training pairs are described one at a time.** 21 of the 308 runs sent the
  objects of several pairs in one call, and the workbench refused it each time.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` take several training pairs in one call, as `execute` runs
    all of them when none is named. The descriptions of training pairs make up
    19% of all calls so far. Whether longer calls bring more mistakes is
    not measured.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** This dataset holds no quote. The 94 datasets hold 88
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
