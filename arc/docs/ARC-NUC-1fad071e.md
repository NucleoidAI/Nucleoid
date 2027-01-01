# ARC-NUC-1fad071e -- A Strip Counts The Blue Squares

Progress record for ARC training puzzle `1fad071e`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/1fad071e.json`](../data/training/1fad071e.json) |
| Instruction dataset | [`dataset.1fad071e.json`](../dataset/dataset.1fad071e.json): the puzzle's 3 original training pairs and its test pair, 42 instances, one per figure of the input; one rule decides an object's kind from its color and volume; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; two are suggested, not applied: let the agent name an object's input cells instead of typing them, and a check for input cells that two objects share; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 31-Dec-2026 and 1-Jan-2027 (UTC): the scored run, stopped at the 30-minute limit, and ten further runs, six of them exact matches, three stopped at the limit, and one without a prediction |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input is a 9 by 9 grid with squares of two by two cells and loose
single cells strewn over it, in the colors 1 (blue) and 2 (red). The output is a
strip of one row and five columns. It holds one blue cell for each blue square,
filled from the left, and the rest of the strip stays empty. Red squares and all
loose cells do not count. The three pairs have two, four, and four blue squares.

`/arc-dataset` chose this puzzle by default, among the 282 training puzzles that
were available. Its largest training matrix has the fewest cells, 81, together
with two other puzzles. It has the fewest cells in all its training matrices
together, 258.

## Gestalt overview

- **Whole grid.** A scatter of small blue and red figures. The output shows a
  short blue bar at the left end of an empty strip.
- **Figures.** Squares of four cells, and loose single cells. Both come in both
  colors.
- **Relations.** The figures lie anywhere, without an order between them. Only
  two things about a figure matter: whether it is blue, and whether it is a
  square.
- **Change.** The picture turns into a number: the length of the bar is the
  number of blue squares. Their places are lost.
- **World model.** One object per figure. The big picture was tried first and
  falls short. The whole grid as one object does not say how many blue squares
  it holds. All blue cells as one object do not say it either, because loose
  cells add to them: the first pair has twelve blue cells, as many as three
  squares, and only two squares.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and the color:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l9100 if $Object.color is 1 and $Object.volume@first > 1 else l1548

if $Object.kind is l9100 and [$Object.width@first, $Object.height@first, $Object.volume@first] is not [2, 2, 4]:
    throw 'Object {{$Object.id}} in color 1 must be one whole square of 2 by 2 cells or a single cell'

if $Object.kind is l9100:
    $Object.x is (count square in Object: square.kind is l9100 and canvas_width * square.y@first + square.x@first < canvas_width * $Object.y@first + $Object.x@first)
    $Object.y is 0
    $Object.width is 1
    $Object.height is 1
    $Object.volume is 1
else:
    $Object.volume is 0
```

- **Kinds.** `l9100` is a blue figure of more than one cell, and `l1548` is any
  other figure.
- **Validation.** A blue figure of more than one cell must be one whole square,
  because the strip shows the number of objects. Two squares described as one
  would count once.
- **Transformation.** Each blue square becomes one cell of the strip. Its column
  is the number of blue squares before it in reading order. Every other figure
  disappears.

The [dataset's page](datasets/1fad071e.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 1,828 programs of the 122
datasets derive from it, and each of its 125 narrowings refuses at least one.

The worker tried 214 descriptions of the training inputs with one thing wrong.
The rules refuse 42 of them, 38 give a drawing without numbers, 4 give a wrong
count, and the rest still give the right one. The same rules without the
validation gave 31 wrong or empty outputs. The 4 wrong counts come from a square
that is listed twice.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 31-Dec-2026 23:08 | timed out (124) | unknown | 1803.8s | 40, 11 refused | 1,047,093 and 53,639 | $0.0762 |
| `further1` | 31-Dec-2026 23:38 | timed out (124) | unknown | 1803.1s | 25, 8 refused | 659,411 and 42,470 | $0.0540 |
| `further2` | 31-Dec-2026 23:40 | timed out (124) | unknown | 1804.0s | 28, 11 refused | 913,988 and 52,888 | $0.0731 |
| `further3` | 31-Dec-2026 23:43 | 0 | 0, an exact match | 1001.0s | 27, 5 refused | 1,106,975 and 30,463 | $0.0704 |
| `further4` | 31-Dec-2026 23:59 | timed out (124) | unknown | 1800.6s | 33, 13 refused | 949,109 and 63,085 | $0.0773 |
| `further5` | 1-Jan-2027 00:08 | 0 | 0, an exact match | 1248.8s | 39, 7 refused | 1,121,599 and 44,412 | $0.0741 |
| `further6` | 1-Jan-2027 00:11 | 0 | 0, an exact match | 927.0s | 25, 5 refused | 840,076 and 32,426 | $0.0620 |
| `further7` | 1-Jan-2027 00:26 | 0 | 0, an exact match | 1242.1s | 37, 9 refused | 863,936 and 50,651 | $0.0640 |
| `further8` | 1-Jan-2027 00:29 | 1 | unknown | 1683.3s | 47, 20 refused | 1,159,310 and 76,080 | $0.0880 |
| `further9` | 1-Jan-2027 00:32 | 0 | 0, an exact match | 512.0s | 21, 2 refused | 648,880 and 21,519 | $0.0467 |
| `further10` | 1-Jan-2027 00:42 | 0 | 0, an exact match | 1363.9s | 40, 8 refused | 1,571,480 and 50,250 | $0.1016 |

Each run was
`bun --no-env-file run agentic 1fad071e --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `b6347d01` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Six of the eleven are exact matches. The other five, the scored run among them,
ended without a prediction, and all in the same way. The agent typed a figure of
a training pair one row or column off, mostly in the third pair, and the
workbench refused the description with `cell_mismatch`. The agent then sent the
same matrices again. Four of these runs were still doing so when the 30-minute
limit stopped them. `further8` gave up after its third turn. None of the five
got as far as running the rules.

Over all runs, the solver refused 99 descriptions of training pairs, 77 of them
of the third pair and nearly all for such a cell. 57 were identical to the call
before. They took 6,715 of the 15,190 seconds of all runs, 44 percent, and 785
of the 1,804 seconds of the scored run.

## Open items

- **Typing matrices is what fails.** This ended all five runs that did not pass.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` take an object's input cells by name, as all cells of its
    color inside its box, and build the matrix in the workbench. The
    [record of `cf98881b`](ARC-NUC-cf98881b.md#open-items) suggests it.
  - New here: in 117 of the 137 figures with a misplaced cell, the figure's own
    statement in the same call already named the right box, color, and volume.
    One description of the third pair holds 946 numbers, and repeating it is
    what used up the time.
- **Input cells that two objects share.** Suggested, not applied, as in the
  [record of `ff28f65a`](ARC-NUC-ff28f65a.md#open-items): in
  `arc/agentic/src/workbench/findings.ts`, report them beside the uncovered
  cells. No run needed it here, but a blue square that is listed twice counts
  twice, and nothing shows it on a test input.
- **Two mistakes that no rule refuses.** A blue square listed twice counts
  twice, and one described as its four single cells does not count. A training
  output shows either mistake, a test input shows neither.
- **The order of the squares.** The pairs leave it open, because all cells of
  the strip look alike. The rules take the reading order.
- **Quote-free spellings.** The one quote of this dataset is the message of its
  `throw`. Its bare spelling is a `SyntaxError`, and a shorter wording that
  Nucleoid accepts loses the object's name. The 122 datasets hold 110 quotes in
  all, and none has a bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
