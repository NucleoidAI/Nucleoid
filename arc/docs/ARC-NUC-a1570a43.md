# ARC-NUC-a1570a43 -- A Figure Slid Between Four Points

Progress record for ARC training puzzle `a1570a43`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/a1570a43.json`](../data/training/a1570a43.json) |
| Instruction dataset | [`dataset.a1570a43.json`](../dataset/dataset.a1570a43.json): the puzzle's 4 original training pairs and its test pair, 10 instances, two per pair, the four points together and the figure; one rule decides each object's kind from its volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; three are suggested, not applied: a check for output states of training pairs without a place, and two as in earlier records, namely no kind with the name of a bound object and a report of input cells that two objects share; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 2-Jan-2027 (UTC): the scored run, an exact match, and ten further runs, nine of them exact matches |
| Updated | 2-Jan-2027 |

## Puzzle

Each training input holds four single cells of color 3, which mark the corners
of a square, and a figure of color 2 that stands partly outside that square. In
the output the figure has slid into the square, by one or two cells straight or
by one cell across. Its box then fills the inside of the square exactly, five by
five cells in every pair. The four corners and the figure's shape stay as they
are.

`/arc-dataset` chose this puzzle by default, among the 257 training puzzles that
were available. Its largest training matrix has the fewest cells, 90, and among
the puzzles of that size its training matrices together have the fewest, 584.

## Gestalt overview

- **Whole grid.** Four posts mark a place, and a figure stands beside it. In the
  output the figure is at its place.
- **Figures.** The red figure is seen first, then the square that the four green
  points draw without lines.
- **Relations.** The box of the figure is as large as the space between the
  points, so the two belong together like a picture and its frame.
- **Change.** The figure slides into the square as a whole. The points stay.
- **World model.** The objects are the two shapes, the four points together and
  the figure. No single point has to be an object, because the box around all
  four says where the figure goes.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9389 if $Object.volume is 4 else l9100

if $Object.kind is null or not exactly 1 twin in Object: twin.kind is $Object.kind:
    throw 'Object {{$Object.id}} must be the only group of four points or the only figure on its canvas'

if $Object.kind is l9100:
    $Object.x is (the frame in Object: frame.kind is l9389).x + 1
    $Object.y is (the frame in Object: frame.kind is l9389).y + 1
```

- **Kind.** `l9389` is the region that stays, the four points. `l9100` is the
  figure. The volume alone decides it.
- **Validation.** An object without a kind is refused, and so are two objects of
  the same kind.
- **Transformation.** The figure starts one cell to the right of the upper left
  point and one cell below it.

The [dataset's page](datasets/a1570a43.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,229 programs of the 147
datasets derive from it, and each of its 129 narrowings refuses at least one.

The worker also ran 96 wrong descriptions of the training inputs. Of these, 40
are refused, 44 still give the right output, and 12 have no place for the
figure, which the solver refuses. None gives a wrong output unseen.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 2-Jan-2027 00:06 | 0 | 0, an exact match | 132.6s | 38, 3 refused | 1,161,275 and 8,305 | $0.0170 |
| `further1` | 2-Jan-2027 00:08 | 1 | unknown | 426.0s | 89, 27 refused | 2,639,041 and 25,889 | $0.0340 |
| `further2` | 2-Jan-2027 00:10 | 0 | 0, an exact match | 144.6s | 21 | 375,405 and 6,066 | $0.0054 |
| `further3` | 2-Jan-2027 00:15 | 0 | 0, an exact match | 136.1s | 23 | 505,954 and 6,040 | $0.0062 |
| `further4` | 2-Jan-2027 00:19 | 0 | 0, an exact match | 181.6s | 43, 10 refused | 1,249,014 and 14,540 | $0.0119 |
| `further5` | 2-Jan-2027 00:23 | 0 | 0, an exact match | 122.8s | 22 | 368,343 and 6,124 | $0.0056 |
| `further6` | 2-Jan-2027 00:26 | 0 | 0, an exact match | 264.8s | 46 | 1,002,597 and 12,140 | $0.0132 |
| `further7` | 2-Jan-2027 00:30 | 0 | 0, an exact match | 183.1s | 39 | 701,501 and 6,858 | $0.0093 |
| `further8` | 2-Jan-2027 00:31 | 0 | 0, an exact match | 120.0s | 22, 1 refused | 497,626 and 6,675 | $0.0065 |
| `further9` | 2-Jan-2027 00:34 | 0 | 0, an exact match | 115.4s | 21, 1 refused | 370,070 and 6,198 | $0.0054 |
| `further10` | 2-Jan-2027 00:35 | 0 | 0, an exact match | 115.4s | 19 | 341,030 and 5,940 | $0.0066 |

Each run was
`bun --no-env-file run agentic a1570a43 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `fe67a3f9` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Ten of the eleven are exact matches, eight in the first turn, the scored run
among them, and `further6` and `further7` in the second. `further1` had no
prediction after three turns.

- **Names.** In `further1`, `further4` and `further6` the agent gave a kind the
  name that its rule uses for the object it looks up, such as `frame`. The rule
  then finds nothing, and the figure has no place in any training pair. The
  workbench returned such states 14 times without a finding. `further1` lost two
  turns to this and `further6` one. `further4` came to other names with its
  fourth choice.
- **Shared cells.** In the third turn of `further1` the agent gave the figure's
  cells to the four points as well. The workbench refused this for the volume
  alone, and accepted it with another volume. The dataset's validation rule then
  refused it, and the agent sent the same again until the turn was over. `run`
  and `further4` made the same mistake and corrected it.

## Open items

- **A missing place passes in training.** Suggested, not applied: in
  `arc/agentic/src/workbench/findings.ts`, let `replay` report an output state
  of a training pair that has cells but no whole number as `x` or `y`. Today
  `replay` compares only numbers, and `unplaced` looks only at the test input
  and at practice copies. The
  [record of `9dfd6313`](ARC-NUC-9dfd6313.md#open-items) saw the same gap when a
  description leaves out an argument, and suggests refusing such a description.
  Here the rules give the `null`, so that would not help. The check would have
  named the fault in all 14 cases above. It is not measured on other datasets.
- **Kinds named like a bound object.** Suggested, not applied, as in the
  [record of `3618c87e`](ARC-NUC-3618c87e.md#open-items): in
  `arc/agentic/src/workbench/tools/modeling.ts`, let `define` refuse rules in
  which a kind has the name of an object that a rule binds. It cost three turns
  here.
- **Input cells that two objects share.** Suggested, not applied, as in the
  records of [`ff28f65a`](ARC-NUC-ff28f65a.md#open-items) and
  [`b0c4d837`](ARC-NUC-b0c4d837.md#open-items): in `findings.ts`, report such
  cells beside `uncovered`, also with a `state_mismatch`. It concerns three runs
  here.
- **The fit is not checked.** Every figure fills the space between the points,
  so the pairs do not show where one of another size would go. The rules put any
  figure one cell inside the upper left point.
- **A wrong division that passes.** Any four cells as one object and all the
  rest as the other satisfy the validation rule. Only the right division gives
  the output, and in each other one the second object mixes points with the
  figure.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw`. Its bare spelling is a `SyntaxError` at the keyword `of`. The 147
  datasets hold 132 quotes in all, and none has a bare spelling with the same
  value. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
