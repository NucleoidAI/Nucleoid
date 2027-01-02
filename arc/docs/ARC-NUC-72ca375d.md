# ARC-NUC-72ca375d -- The One Figure That Is Its Own Mirror Image Cut Out

Progress record for ARC training puzzle `72ca375d`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/72ca375d.json`](../data/training/72ca375d.json) |
| Instruction dataset | [`dataset.72ca375d.json`](../dataset/dataset.72ca375d.json): the puzzle's 3 original training pairs and its test pair, 12 instances, three figures per pair; one rule decides each object's kind from the empty cells in its box; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; three are suggested, not applied: let the agent name an object's cells instead of typing them, and limit the examples it reads, both as in earlier records, and report a test input for which nothing is drawn; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 2-Jan-2027 (UTC): the scored run and ten further runs, all exact matches |
| Updated | 2-Jan-2027 |

## Puzzle

Each of the three training inputs shows three small figures, each in one color,
on an empty ground of ten by ten cells. The output is the one figure whose left
half mirrors its right half, cropped to its box, and the rest is gone. In two
pairs that figure is mirrored only left to right. In the third it is a full
square, which looks the same in every mirror. No other figure looks the same
after any mirroring or turn.

`/arc-dataset` chose this puzzle by default, among the 250 training puzzles that
were available. Its largest training matrix has the fewest cells, 100, and among
the puzzles of that size its training matrices together have the fewest, 320.

## Gestalt overview

- **Whole grid.** Three small figures, each in one color, lie scattered on an
  empty ground. The output shows only one of them, cut out to its box.
- **Figures.** One figure is even on both sides, and the other two are lopsided.
- **Relations.** The figures do not touch. What counts lies within each of them:
  whether its left half mirrors its right half.
- **Change.** The grid shrinks to the even figure, which keeps its shape and its
  color. The other two are gone.
- **World model.** Each object is one whole figure. The whole grid as one object
  falls short, because its box and its number of cells do not say which figure
  stays. A figure's own box and number of cells fall short as well: three
  figures have six cells in a box of two by four, and only two of them stay. So
  the class also takes the places of the empty cells in the box.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and `holes`, the `[column, row]` places of
the empty cells in the figure's box, counted from its top left corner:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, holes: list):

$Object.kind is l3075 if all hole in $Object.holes: [$Object.width - 1 - hole[0], hole[1]] in $Object.holes else l1360

if $Object.volume@first + $Object.holes.length is not $Object.width * $Object.height:
    throw 'Figure {{$Object.id}} must have one hole for each empty cell of its box'

if $Object.kind is l3075 and not exactly 1 figure in Object: figure.kind is l3075:
    throw 'Figure {{$Object.id}} must be the only figure on its canvas that is its own mirror image'

if $Object.kind is l3075:
    $Object.x is 0
    $Object.y is 0
else:
    $Object.volume is 0
```

- **Kind.** `l3075` is a figure that is its own mirror image, left to right, and
  `l1360` is one that is not. The rule mirrors the holes, because they are
  mirrored exactly when the cells are, and there are fewer of them.
- **Validation.** `holes` names one place for each empty cell of the box,
  because the solver does not measure the list. And only one figure may be its
  own mirror image.
- **Transformation.** That figure moves to the output's origin. The others keep
  no cell.

The [dataset's page](datasets/72ca375d.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,331 programs of the 152
datasets derive from it, and each of its 129 narrowings refuses at least one.

In the training pairs the figure that stays also fills the largest share of its
box. The worker took the symmetry before it read the test pair, because every
figure that stays has it and no other training figure has any.

It compared three ways to state a figure's shape, by its holes, its points and
its columns, on about 160 descriptions of the training inputs with one thing
wrong. None drew a wrong picture. With the holes, 79 of 156 are refused, 64 give
the right output, and 13 draw nothing. Of 84 more descriptions whose holes are
counted right and misplaced, 8 are refused, 55 give the right output, and 21
draw nothing.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 2-Jan-2027 05:32 | 0 | 0, an exact match | 159.6s | 22, 1 refused | 704,592 and 6,120 | $0.0115 |
| `further1` | 2-Jan-2027 05:40 | 0 | 0, an exact match | 143.1s | 20, 1 refused | 532,378 and 6,214 | $0.0124 |
| `further2` | 2-Jan-2027 05:36 | 0 | 0, an exact match | 138.6s | 22, 2 refused | 574,572 and 6,319 | $0.0096 |
| `further3` | 2-Jan-2027 05:35 | 0 | 0, an exact match | 285.9s | 69, 2 refused | 2,866,653 and 9,189 | $0.0445 |
| `further4` | 2-Jan-2027 05:43 | 0 | 0, an exact match | 138.2s | 17 | 411,849 and 5,764 | $0.0108 |
| `further5` | 2-Jan-2027 05:47 | 0 | 0, an exact match | 153.8s | 28, 2 refused | 794,131 and 6,724 | $0.0104 |
| `further6` | 2-Jan-2027 05:50 | 0 | 0, an exact match | 92.2s | 23 | 554,799 and 6,179 | $0.0086 |
| `further7` | 2-Jan-2027 05:50 | 0 | 0, an exact match | 133.2s | 20, 4 refused | 527,719 and 14,501 | $0.0113 |
| `further8` | 2-Jan-2027 05:51 | 0 | 0, an exact match | 126.7s | 22, 1 refused | 564,440 and 6,132 | $0.0087 |
| `further9` | 2-Jan-2027 05:52 | 0 | 0, an exact match | 125.7s | 26, 1 refused | 588,790 and 7,443 | $0.0093 |
| `further10` | 2-Jan-2027 05:54 | 0 | 0, an exact match | 237.3s | 77, 9 refused | 6,386,957 and 18,710 | $0.0467 |

Each run was
`bun --no-env-file run agentic 72ca375d --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `cb37261e` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
All eleven are exact matches, nine of them in the first turn. `further3` and
`further10` needed a second one. The first turn of `further3` went to 46 calls
of `examples` and ended before any rules. That of `further10` went to 43 such
calls and then to one description of the test input, sent six times. The numbers
of all three figures were right in it, and two cells of one matrix were
misplaced.

## Open items

- **Typed matrices.** Suggested, not applied, as in the
  [record of `cf98881b`](ARC-NUC-cf98881b.md#open-items): in
  `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` take an
  object's input cells by its colors and its box. That names every figure here,
  and the six refused descriptions of `further10` would have been right.
- **Examples without end.** Suggested, not applied, as in the
  [record of `bd4472b8`](ARC-NUC-bd4472b8.md#open-items): in
  `arc/agentic/src/workbench/tools/study.ts`, refuse further unrelated examples
  after a set number. They filled most of the two lost turns.
- **An empty prediction.** One misplaced hole in the test figure that stays
  leaves nothing to draw, and `submit` accepts that without an open check, as
  the worker showed offline. It suggests, not applied: in
  `arc/agentic/src/workbench/tools/composition.ts`, report a test input for
  which nothing is drawn although every training output has cells. The
  [record of `a740d043`](ARC-NUC-a740d043.md#open-items) already describes the
  case. No run here had such a prediction.
- **Another axis.** All three training figures that stay are mirrored left to
  right. Whether a figure that is mirrored only top to bottom would stay too is
  open, because no training pair shows one.
- **Another page.** The [page of `662c240a`](datasets/662c240a.md) says that no
  other dataset names a figure by its symmetry. This dataset makes that untrue.
  A round does not change the page of another dataset.
- **Quote-free spellings.** This dataset has two quotes, the messages of its two
  `throw` statements. Written bare, the first is a `SyntaxError`, and the second
  raises a `ReferenceError` instead of its text. The 152 datasets hold 139
  quotes in all, and none has a bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
