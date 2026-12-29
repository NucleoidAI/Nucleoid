# ARC-NUC-f9012d9b -- Show the Missing Piece of a Pattern

Progress record for ARC training puzzle `f9012d9b`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/f9012d9b.json`](../data/training/f9012d9b.json) |
| Instruction dataset | [`dataset.f9012d9b.json`](../dataset/dataset.f9012d9b.json): the puzzle's 3 original training pairs and its test pair, 4 pattern instances, one per pair; the rules shrink the whole pattern to the piece that its gap hides; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the plural description of [NUC 228](../../docs/nuc-0228.md), the integer ranges of [NUC 148](../../docs/nuc-0148.md), the membership test of [NUC 97](../../docs/nuc-0097.md), the flat mapping of [NUC 41](../../docs/nuc-0041.md), the slice of [NUC 61](../../docs/nuc-0061.md), the subscript with two axes of [NUC 180](../../docs/nuc-0180.md), the distinct values of [NUC 71](../../docs/nuc-0071.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; one is suggested, not applied: compare lists of places with an object's cells and with the empty cells of its box |
| Solver runs | 11 local runs of `agentic` on 29-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 29-Dec-2026 |

## Puzzle

Each training input is a square grid with one pattern in two colors. The pattern
repeats after two or three columns and rows. One rectangular piece of it is
missing. The output is that piece.

`/arc-dataset` chose this puzzle by default, among the 322 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 49.

## Gestalt overview

- **Whole grid.** An input looks like a piece of wallpaper with a hole in it.
  The output is a small grid without an empty cell.
- **Figures.** One pattern in two colors and one rectangular gap. The gap lies
  at the lower left, at the top edge, and at the lower right.
- **Relations.** The pattern repeats in both directions with the same period, so
  it shows elsewhere what the gap hides. Pattern and gap together fill the grid.
- **Change.** The whole pattern shrinks to its missing piece, as large as the
  gap and in the colors that the repetition asks for.
- **World model.** One object per grid, the whole pattern. The gap is no object,
  because it has no cell. It is a property of the pattern, the list `holes`.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is the whole pattern. It takes the standard entries without `kind`, then
`holes`, the `[column, row]` places of its empty cells, and `period`, the number
of columns and of rows after which the pattern starts over:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, holes: list, period: int):

$Object.kind is l9100 if $Object.volume@first + $Object.holes.length is $Object.width@first * $Object.height@first else unknown

if $Object.kind is not l9100 or Object.length > 1 or $Object.volume is not $Object.source_cells.length:
    throw 'Pattern {{$Object.id}} must be the only object on its canvas and show every cell of its one rectangular gap again, whole periods away'

if $Object.kind is l9100:
    $Object.width is $Object.holes[:, 0].distinct().length
    $Object.height is $Object.holes[:, 1].distinct().length
    $Object.volume is $Object.width * $Object.height
    $Object.source_cells is $Object.holes.flatMap(hole => (those row in $Object.y..<$Object.y + $Object.height@first, column in $Object.x..<$Object.x + $Object.width@first: (row - hole[1]) % $Object.period is 0 and (column - hole[0]) % $Object.period is 0 and [column, row] not in $Object.holes)[:1])
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** A pattern whose cells and holes fill its box is the figure `l9100`.
  [`dataset.94f9d214.json`](../dataset/dataset.94f9d214.json) uses the same
  condition with the size of a panel.
- **Size.** The piece is as wide and as high as the gap. Its volume follows from
  both, because it has no empty cell.
- **Colors.** A state holds no color. `source_cells` names for every hole the
  first cell of the pattern that lies whole periods away and is no hole itself.
  Whoever draws the piece copies its colors from there.
- **Validation.** The pattern must be the only object. Its gap must be one
  rectangle, and every cell of it must be shown again. Two pieces would be drawn
  over each other, and the other two assumptions stand behind the volume and the
  colors.
- **Quotes.** The message of the validation rule is the only one. Accepted
  Nucleoid cannot do without it.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Eighteen readings were tried, and five fit all three pairs. The worker compared
them on every other rectangular gap that leaves the box of a training pattern
whole. There are 1,051, and for 981 of them the pattern shows every missing cell
again:

| A missing cell looks like | Gaps filled rightly, of 981 |
| --- | --- |
| a cell whole periods away in any direction | 981, taken |
| the same cell of one whole block, as large as the gap and whole periods away | 905 |
| a cell whole periods away in its row | 774 |
| a cell whole periods away in its column | 774 |
| the same cell of the pattern's top left tile | 634 |

The other four are special cases of the first. Mirror images and turns of the
pattern do not fit. The caller had found the period, and that no mirror image
fits, before the handoff.

### What the worker compared

| Formulation | Why not taken |
| --- | --- |
| `source_cells` stated last in the case | taken |
| The same list, stated first in the case | the check would refuse all three training patterns, because it would see the new list beside the old volume |
| The list found first, and deciding the kind | one rule more, and it searches before the kind is known |
| The same cells found by stepping through the ranges | the same states with 29 more characters; it is faster on large grids, but the taken form needs at most 4.9 seconds for a made-up 30 by 30 grid, where a program may take 60 |
| A gap of any shape | 259 of 500 wrong descriptions draw a wrong picture, instead of 50 |
| Any number of objects | 44 of 544 divisions of the patterns draw a wrong picture, instead of none |

### What the rules do with other input

Each of the 500 descriptions has one thing wrong. The rules refuse 379 of them.
56 still give the right output, 15 draw nothing or leave a color open, and 50
draw a wrong picture. These 50 name the right number of holes in wrong places or
a wrong period. The solver measures neither, so it does not notice them.

Of 541 divisions of the patterns into two or more objects the rules refuse every
one.

### Checks

The caller sent the first version back once, before any run, for three points of
form. The check refused correct patterns when it stood before the case. It stood
last, unlike in the other datasets whose rules select the kind. And the places
counted from the pattern's own corner, while seven of the nine datasets in which
this matters count them from the grid's corner, like `x` and `y`. The caller
decided these points on the training pairs alone, and they changed no mask,
description, or state.

The worker had fixed what the rules say before it read the test pair. It said
that it vaguely remembered this public puzzle's test grid. It did not use that
and based its choice on the table above.

The rules now give the same states in all six orders, declared before or after
the object.

The [dataset grammar](../arc.ebnf) gained three forms: a plural description over
two ranges, as in `those row in 0..<5, column in 0..<5: …`; a slice with only an
end, `[:1]`; and `not in` before a list. A throwaway recognizer derives all
1,175 programs of the 83 datasets from the grammar, and at least one of them
needs each alternative, optional part, and repetition of its syntax rules. The
grammar changed only after the last run.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 4 input states and all 4 output states come out again, and so do the
stored input and output states of all 83 datasets, 859 of 859 each. While the
worker was busy, [NUC 287](../../docs/nuc-0287.md) changed the runtime. These
checks and all runs used the new one. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 79th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `3af2c5a8`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 29-Dec-2026 22:33 | 0 | 0, an exact match | 126.2s | 22 | 269,384 and 2,048 | $0.0115 |
| `further1` | 29-Dec-2026 22:37 | 0 | 0, an exact match | 88.5s | 18, 1 refused | 280,486 and 4,977 | $0.0054 |
| `further2` | 29-Dec-2026 22:36 | 0 | 0, an exact match | 87.4s | 17 | 244,231 and 1,864 | $0.0093 |
| `further3` | 29-Dec-2026 22:38 | 0 | 0, an exact match | 82.1s | 18 | 298,426 and 1,905 | $0.0044 |
| `further4` | 29-Dec-2026 22:39 | 0 | 0, an exact match | 79.1s | 18 | 254,457 and 1,906 | $0.0068 |
| `further5` | 29-Dec-2026 22:39 | 0 | 0, an exact match | 90.0s | 24 | 560,601 and 2,161 | $0.0072 |
| `further6` | 29-Dec-2026 22:40 | 0 | 0, an exact match | 83.8s | 19, 1 refused | 279,988 and 2,472 | $0.0058 |
| `further7` | 29-Dec-2026 22:41 | 0 | 0, an exact match | 78.2s | 17 | 244,189 and 1,864 | $0.0042 |
| `further8` | 29-Dec-2026 22:42 | 0 | 0, an exact match | 79.4s | 17 | 244,189 and 1,864 | $0.0048 |
| `further9` | 29-Dec-2026 22:43 | 0 | 0, an exact match | 82.2s | 18 | 260,313 and 1,913 | $0.0063 |
| `further10` | 29-Dec-2026 22:44 | 0 | 0, an exact match | 82.2s | 21 | 331,871 and 2,107 | $0.0045 |

Each run was
`bun --no-env-file run agentic f9012d9b --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `331bf60f` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

In every run the agent read this dataset first and took over its rules
unchanged, apart from the name of the kind. It defined them once, and no
training pair failed. All 11 descriptions of the test input measure the pattern
correctly, and every test drawing shows what its state names. The workbench
refused 2 of 209 calls.

**The practice copies went badly.** A practice copy is a training pattern that
is moved and turned, so no example describes it. The logs hold 12 of them. The
agent gave each one the right period but a wrong list of holes. None of its
drawings shows what the state names. Nine show the training output without the
turn. One is right, because its single cell looks the same in every turn. The
solver let 11 of the 12 pass, because it compares only size and volume, and it
skipped the one that was empty. So these runs show that the agent can follow the
rules, not that it can measure a new pattern.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **Wrong lists of places go unnoticed.** The solver measures the numbers in a
  description but not its lists. So far 40 runs of four puzzles use a list that
  it could measure. All 120 lists of test objects are right, but the datasets
  that the agent reads already hold them. Of the 107 practice copies in the
  logs, 61 have a wrong list.
  - Suggested, not applied, as in the records of
    [`99b1bc43`](ARC-NUC-99b1bc43.md) and [`a87f7484`](ARC-NUC-a87f7484.md): in
    `arc/agentic/src/workbench/findings.ts`, let `misdescribed` compare a list
    of `[column, row]` places with the object's cells, wherever the two agree
    for every training object. This puzzle adds that the list may also name the
    empty cells of the object's box.
  - The comparison refuses 60 of the 61 lists, 11 of them in this puzzle. The
    last one, in `further1`, counts from the pattern's own corner. The training
    pairs cannot tell that corner from the grid's.
  - With one training pair left out at a time, it judges 51 lists of 7 datasets
    and raises 2 false alarms, in [`1b2d62fb`](../dataset/dataset.1b2d62fb.json)
    and [`94f9d214`](../dataset/dataset.94f9d214.json). Their `holes` belong to
    a part of the grid, not to the object's box. So for empty cells it should
    judge practice copies only, or leave the agent a way to insist.
  - As the solver stands, a refused description skips its practice pair. The
    agent would have to be allowed to correct the list. Whether that helps it is
    not measured.
- **A drawing can ignore its state.** Here the state names an input cell for
  every output cell, so the solver could compare the colors. Of the 83 datasets
  only this one has such a list. No change is suggested for one dataset.
- **The corner that `holes` count from.** Every pattern of this puzzle starts at
  the grid's corner, so its pairs cannot show whether `holes` count from the
  grid or from the pattern. Only the names `$Object.x` and `$Object.y` in the
  rule say so. The worker tried both on 36 moved and turned copies. Counted from
  the grid, all are right. Counted from the pattern, 12 are right, 16 give a
  wrong picture, and 8 leave a cell without a color.
- **Quote-free spellings.** This dataset holds one quote, the message of its
  validation rule. The 83 datasets hold 81 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
