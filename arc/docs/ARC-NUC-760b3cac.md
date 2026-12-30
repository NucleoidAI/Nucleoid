# ARC-NUC-760b3cac -- Mirror the Figure toward the Raised End

Progress record for ARC training puzzle `760b3cac`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/760b3cac.json`](../data/training/760b3cac.json) |
| Instruction dataset | [`dataset.760b3cac.json`](../dataset/dataset.760b3cac.json): the puzzle's 3 original training pairs and its test pair, 8 figure instances, two per pair; the lower figure says on which side the upper one gains its mirror image; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the counting quantifier of [NUC 176](../../docs/nuc-0176.md), the quantifier `any` of [NUC 62](../../docs/nuc-0062.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; one new suggestion, to check an extra number such as `top_x`, and three that earlier records make as well |
| Solver runs | 11 local runs of `agentic` on 30-Dec-2026 (UTC): the scored run was an exact match, and so were nine of ten further runs; the tenth differs by 2 |
| Updated | 30-Dec-2026 |

## Puzzle

Each training input is a grid of 6 rows and 9 columns with two figures in its
middle three columns, one above the other, each in a color of its own. The lower
figure is a bar with a foot and one raised end, at the left in two pairs and at
the right in one. The output keeps both figures and draws the upper one once
more, as its left-right mirror image right beside it, on the side of the raised
end.

`/arc-dataset` chose this puzzle by default, among the 309 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 54, and its training matrices have 324
cells in all.

## Gestalt overview

- **Whole grid.** An input is a mostly empty grid with two figures stacked in
  the middle. An output is the same picture with the upper figure twice as wide.
- **Figures.** Two: the upper one, which has another shape in every pair, and
  the lower one, which is always the same bar with a foot and a raised end.
- **Relations.** The two stand one above the other in the same columns, one in
  each half of the grid. The raised end points to the free columns on its side.
- **Change.** Nothing moves. The upper figure gains its mirror image on the side
  that the lower one names.
- **World model.** Two objects per grid, the figures seen first. This
  big-picture model was the start, and it was enough. Nothing finer is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and one more, `top_x`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, top_x: int):

$Object.kind is l9100 if $Object.y < canvas_height / 2 else l9389

if not exactly 1 twin in Object: twin.kind is $Object.kind:
    throw 'Object {{$Object.id}} must be the only one of its kind'

if $Object.kind is l9100:
    $Object.mirror_direction is left if any pointer in Object: pointer.kind is l9389 and pointer.top_x is pointer.x else right
    $Object.x is $Object.x@first - ($Object.width@first if $Object.mirror_direction is left else 0)
    $Object.width is 2 * $Object.width@first
    $Object.volume is 2 * $Object.volume@first
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **`top_x`.** The column of the object's first cell, read row by row. For the
  lower figure that is its raised end. None of the numbers that the solver
  measures tells the two lower figures apart, so one entry more has to.
- **Kind.** `l9100` is the figure in the upper half, which gains its mirror
  image. `l9389` is the one in the lower half, which stays. Of the measured
  numbers, only the row tells the two apart in every training pair.
- **Direction.** `mirror_direction` says on which side the new half lies, and
  that it is a mirror image, not a second copy or a half turn.
- **Validation.** Each object must be the only one of its kind. The parts of a
  divided figure would each be mirrored over an edge of their own.
- **Quotes.** One, the message of the validation rule. Its bare spelling is a
  `SyntaxError`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Of 1,344 ways to add one more copy of either figure, turned or mirrored,
anywhere in the grid, no other gives all three outputs. Three things never
appear, because every figure stands in the middle three columns:

- **An image past the edge.** At the left it would get a negative `x`, which the
  solver reports. At the right it would widen the grid.
- **Figures with other columns.** The mirror line is the edge of the upper
  figure, which in every pair is that of the lower one too.
- **Figures of another size.** The rules name none.

### What the worker compared

| Formulation | Result |
| --- | --- |
| The side from the column of the raised end, `top_x` | taken |
| The side from an `orientation` of 90 or 270 | as short, with one entry less, but a reader has to guess the angle, and [`dataset.fafffa47.json`](../dataset/dataset.fafffa47.json) gives this outline the angle 0 |
| The raised end as a third object | one object more per grid, for a part of a figure |
| Three kinds, one per side | longer |
| The kind by the volume | refuses the first pair, where both figures have 5 cells |
| The kind by "another object lies below" | refuses every pair, because objects are created one at a time |
| No validation rule | 450 of 504 divisions into objects give a wrong picture, not 37 |

### What the rules do with other input

The worker divided the training grids into objects in 504 ways. The rules refuse
464 of them, 37 give a wrong picture, and 3, the whole figures, give the right
one. Of 602 descriptions with something wrong, the rules refuse 47, and 209
still give the right output. The solver would notice 314 of the other 346 when
it measures the objects, and 26 by the output of their training pair. Of those
26, 23 give the lower figure a wrong `top_x`, which nothing would notice on a
test input.

The solver's practice copies turn each figure by a quarter. The first cell of
the turned lower figure then lies in its middle column, so the rules mirror all
three copies to the right.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff. All orders of the three rules and the two
objects give the same states, 480 of 480.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 8 input states and all 8 output states come out again, and so do the
stored input and output states of all 96 datasets, 986 of 986 each. No hint was
given.

The [dataset grammar](../arc.ebnf) already fits. All 1,353 programs of the 96
datasets derive from it, and each of its 112 narrowings refuses at least one of
them.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 92nd puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `7447852a`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 30-Dec-2026 14:20 | 0 | 0, an exact match | 130.7s | 22, 1 refused | 525,523 and 5,543 | $0.0063 |
| `further1` | 30-Dec-2026 14:23 | 0 | 0, an exact match | 93.7s | 26, 1 refused | 713,221 and 4,307 | $0.0074 |
| `further2` | 30-Dec-2026 14:24 | 0 | 0, an exact match | 130.2s | 35, 1 refused | 664,241 and 6,181 | $0.0095 |
| `further3` | 30-Dec-2026 14:25 | 0 | 0, an exact match | 93.7s | 22 | 508,286 and 4,083 | $0.0069 |
| `further4` | 30-Dec-2026 14:27 | 0 | 0, an exact match | 173.7s | 45, 1 refused | 976,975 and 5,780 | $0.0134 |
| `further5` | 30-Dec-2026 14:28 | 0 | 0, an exact match | 108.2s | 25 | 697,139 and 4,312 | $0.0071 |
| `further6` | 30-Dec-2026 14:30 | 0 | 0, an exact match | 89.3s | 19 | 345,301 and 4,832 | $0.0054 |
| `further7` | 30-Dec-2026 14:31 | 2 | 2 | 110.5s | 32, 2 refused | 896,546 and 5,526 | $0.0085 |
| `further8` | 30-Dec-2026 14:32 | 0 | 0, an exact match | 190.0s | 84, 2 refused | 10,181,818 and 8,056 | $0.0580 |
| `further9` | 30-Dec-2026 14:33 | 0 | 0, an exact match | 88.8s | 23, 2 refused | 446,873 and 4,410 | $0.0054 |
| `further10` | 30-Dec-2026 14:34 | 0 | 0, an exact match | 79.8s | 23 | 554,702 and 4,150 | $0.0062 |

Each run was
`bun --no-env-file run agentic 760b3cac --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `feffc328` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**Ten of eleven runs drew the test output right.** All took over this dataset's
rules unchanged, apart from the names of the kinds. The solver renames these in
its examples, and in the scored run the agent chose its own, `top` and `bottom`.
All runs described both test objects right. In `further7` the drawing of the
upper figure has one cell of its mirror image in the wrong place. Its box and
its number of cells are right, so the workbench noticed nothing.

**Practice went badly.** The agent described 19 practice copies of the pair of
figures.

- **`top_x` was wrong for 16 of the 19 lower figures.** For 14 of them the agent
  gave the column where the box begins, so the rules mirrored the upper figure
  to the left instead of to the right.
- **Only one of the 19 drawings of the upper figure is right.** The workbench
  accepted four. In the other three the agent had drawn the first training
  pair's output, although the copy is turned.
- **Nine drawings were empty**, in three runs.

**One run read 56 examples before it wrote a rule.** That is more than half of
the 96 datasets. This run, `further8`, made up $0.0580 of the $0.1342 that all
eleven runs cost. In `further4` the agent asked for the same example over
and over, so the workbench let it start over.

The workbench refused 10 of 356 calls, all of them around the practice copies.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **A wrong extra number goes unnoticed.** The workbench compares only the six
  standard numbers and the color with an object's cells, so nothing checks
  `top_x` on a new object.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdescribed` look for one simple measure, such as the column of the first
    cell, that gives the extra number in every training object, and compare new
    objects with it. Offline it refuses 24 of the 38 practice descriptions here,
    all of them wrong, and accepts all 22 test descriptions. Of 18 such numbers
    in today's datasets, 11 follow a measure that was tried. With each training
    pair held out in turn, there is one false alarm in 140 objects, for the
    `period` of `dataset.f9012d9b.json`.
- **A drawing with the right box and number of cells passes**, as said above.
  - Suggested, not applied, as in the records of
    [`f25ffba3`](ARC-NUC-f25ffba3.md) and [`67e8384a`](ARC-NUC-67e8384a.md): in
    the same file, let `misdrawn` require that an object's own cells stay where
    every training drawing keeps them. That refuses the three wrong practice
    drawings that passed here. Where at least three training pairs show drawings
    that grow into their own mirror image, let it require that of new drawings
    too. That refuses the wrong test drawing of `further7` and none of the other
    ten. Neither check raises a false alarm on today's datasets, with 180 and 56
    drawings judged.
- **Empty drawings use up a practice copy.** Suggested, not applied, as in the
  record of [`93b581b8`](ARC-NUC-93b581b8.md): in
  `arc/agentic/src/workbench/tools/composition.ts`, refuse an empty drawing
  without counting it when the state has cells to draw.
- **A run can read examples without end.** Suggested, not applied, as in the
  record of [`bd4472b8`](ARC-NUC-bd4472b8.md): in
  `arc/agentic/src/workbench/tools/study.ts`, refuse further unrelated examples
  after a set number. It happened in 2 of the 330 runs of this command so far
  that reached the model, and both still drew the right output.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** The dataset's one quote waits for them. The 96
  datasets hold 89 in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
