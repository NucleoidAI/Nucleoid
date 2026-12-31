# ARC-NUC-9172f3a0 -- A Picture Grows to Three Times Its Scale

Progress record for ARC training puzzle `9172f3a0`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/9172f3a0.json`](../data/training/9172f3a0.json) |
| Instruction dataset | [`dataset.9172f3a0.json`](../dataset/dataset.9172f3a0.json): the puzzle's 2 original training pairs and its test pair, 3 instances, one picture per pair; one rule decides an object's kind from its place and its size; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; one is suggested, not applied: no `submit` over a test drawing that contradicts its output state while a turn is left; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 31-Dec-2026 (UTC): the scored run, an exact match, and ten further runs, eight of them exact matches |
| Updated | 31-Dec-2026 |

## Puzzle

Each training input is a grid of 3 by 3 cells with one picture in two or three
colors. The output has 9 by 9 cells and shows the same picture at three times
its scale. Every cell has become a block of three by three cells in its color,
and what was empty stays empty.

`/arc-dataset` chose this puzzle by default, among the 284 training puzzles that
were available. Its largest training matrix has the fewest cells, 81. All its
training matrices together have 180.

## Gestalt overview

- **Whole grid.** One picture that fills its grid. The output is the same
  picture, seen from closer up.
- **Figures.** The picture as a whole. Its cells touch, and no part of it plays
  a role of its own.
- **Relations.** The picture reaches all four edges of its grid, before and
  after.
- **Change.** Everything grows threefold from the top-left corner: the place,
  the width, the height, and each cell.
- **World model.** One object per grid, the whole picture. This big-picture
  model was the start, and it was enough. Nothing finer is needed.

## Dataset

The dataset holds the two original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes only the six standard entries:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if canvas_width >= $Object.x@first + $Object.width@first and canvas_height >= $Object.y@first + $Object.height@first else unknown

if $Object.kind is l9100:
    $Object.scale is 3
else:
    $Object.scale is 0

$Object.x is $Object.scale * $Object.x@first

$Object.y is $Object.scale * $Object.y@first

$Object.width is $Object.scale * $Object.width@first

$Object.height is $Object.scale * $Object.height@first

$Object.volume is $Object.scale ** 2 * $Object.volume@first
```

- **Kind.** `l9100` is a single shape that ends on its canvas. It decides only
  the scale, and an object of no kind has the scale 0, which leaves it no cell.
- **Transformation.** Place, width, and height follow from the scale, and the
  volume from its square. Each relation is stated once, for every object.
- **No validation rule.** Each object grows on its own, so even a picture
  described in parts gives the right output. The dataset therefore holds no
  quote.

The [dataset's page](datasets/9172f3a0.md) describes it in full. The class and
the rules are those of the dataset of [`c59eb873`](ARC-NUC-c59eb873.md), whose
pictures grow to twice their scale. The [dataset grammar](../arc.ebnf) already
fits: all 1,775 programs of the 120 datasets derive from it, and each of its 125
narrowings refuses at least one.

The worker compared two other rule sets, one with all statements in a single
block and one whose kind asks only for a volume above 0. The first behaves
alike. The second accepts objects without a width or a height, which nothing can
draw then.

It also tried 24 descriptions of the training pictures with one thing wrong.
Without a place, a width, or a height nothing is drawn, in 8 of them, and the
other 16 still give the right output. All 104 ways to divide the two pictures
into objects give it too.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 31-Dec-2026 21:49 | 0 | 0, an exact match | 102.2s | 24, 1 refused | 347,382 and 2,645 | $0.0063 |
| `further1` | 31-Dec-2026 21:52 | 0 | 0, an exact match | 101.1s | 21, 1 refused | 299,329 and 3,365 | $0.0088 |
| `further2` | 31-Dec-2026 21:50 | 24 | 24 | 104.1s | 23, 1 refused | 385,218 and 3,098 | $0.0096 |
| `further3` | 31-Dec-2026 21:51 | 0 | 0, an exact match | 107.6s | 26, 1 refused | 356,514 and 2,812 | $0.0091 |
| `further4` | 31-Dec-2026 21:54 | 0 | 0, an exact match | 294.9s | 43, 1 refused | 736,955 and 6,777 | $0.0233 |
| `further5` | 31-Dec-2026 21:56 | 0 | 0, an exact match | 114.0s | 20 | 236,061 and 2,216 | $0.0102 |
| `further6` | 31-Dec-2026 21:57 | 0 | 0, an exact match | 119.9s | 17 | 228,688 and 2,758 | $0.0086 |
| `further7` | 31-Dec-2026 21:59 | 0 | 0, an exact match | 179.8s | 22 | 241,448 and 2,358 | $0.0093 |
| `further8` | 31-Dec-2026 22:00 | 24 | 24 | 171.1s | 22, 1 refused | 354,461 and 2,813 | $0.0162 |
| `further9` | 31-Dec-2026 22:01 | 0 | 0, an exact match | 243.1s | 20, 2 refused | 327,993 and 3,841 | $0.0120 |
| `further10` | 31-Dec-2026 22:03 | 0 | 0, an exact match | 266.7s | 25, 5 refused | 393,228 and 5,662 | $0.0169 |

Each run was
`bun --no-env-file run agentic 9172f3a0 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `746c0d7c` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Nine of the eleven are exact matches. `further2` and `further8` ended with a
prediction that differs by 24. In both, the agent drew the test picture 8
columns wide where its output state says 9, and the workbench reported this as
`drawing_mismatch`. The agent sent the same drawing again, twice in `further2`
and once in `further8`, and then called `submit` with `override`. The solver
refused 13 calls over all runs, and `further4` needed a second turn.

## Open items

- **A drawing that contradicts its state gets submitted.** This ended the two
  further runs that did not pass.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/composition.ts`,
    let `submit` accept no override of a `drawing_mismatch` on a test drawing
    while a turn is left. The
    [record of `2dee498d`](ARC-NUC-2dee498d.md#open-items) suggests the same for
    a check on a training pair.
- **Nine copies instead of one enlargement.** Three by three, they have the same
  box and the same volume, so the workbench would accept them, as the worker
  notes. The [record of `c59eb873`](ARC-NUC-c59eb873.md#open-items) suggests a
  check that would notice it.
- **The factor.** Both training grids are 3 by 3, so the pairs leave open
  whether the factor is always 3 or the side of the grid. The rules take the
  fixed 3, which is simpler.
- **The page of `c59eb873`.** It says that no other dataset uses the power `**`.
  This dataset does, so the [page](datasets/c59eb873.md) needs a correction.
- **Quote-free spellings.** This dataset has no quote. The 120 datasets hold 109
  in all, and none has a bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
