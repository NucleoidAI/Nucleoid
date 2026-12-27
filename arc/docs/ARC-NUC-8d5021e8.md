# ARC-NUC-8d5021e8 -- Mirror the Grid Left, Up, and Down

Progress record for ARC training puzzle `8d5021e8`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/8d5021e8.json`](../data/training/8d5021e8.json) |
| Instruction dataset | [`dataset.8d5021e8.json`](../dataset/dataset.8d5021e8.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one per pair; one rule decides the figure's kind from its place and its box; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the item words of [NUC 95](../../docs/nuc-0095.md), the comparison `is` of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; two are suggested, not applied: check that a drawing shows the input's cells where the training drawings show them, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a grid of 3 rows and 2 columns with one figure of a
single color. The output is twice as wide and three times as high. It shows the
input grid six times: as it is on the right of the middle row, and elsewhere as
the mirror image of its neighbors over the edge between them.

`/arc-dataset` chose this puzzle by default, among the 344 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36. Of the available puzzles with that
count, its training matrices have the fewest in total, 126.

## Gestalt overview

- **Whole grid.** Each input shows one small figure. Each output shows it six
  times, in two columns and three rows, and its left half mirrors its right
  half.
- **Figures.** One figure per input, with 2, 4, and 2 cells, whether they touch
  or not.
- **Relations.** Copies that stand side by side mirror each other from left to
  right, and copies that stand one above the other from top to bottom. The
  original is the right one in the middle row.
- **Change.** The grid is mirrored over its left edge, and the two then over
  their top and bottom edges. Of the 4,096 ways to fill the six places with the
  grid or a mirror image of it, only this one gives all three training outputs.
- **World model.** One object per grid, the whole figure. It is mirrored as one,
  so nothing finer is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is the whole figure, every nonzero cell of its grid. It takes the
standard entries without `kind`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if canvas_width >= $Object.x@first + $Object.width@first and canvas_height >= $Object.y@first + $Object.height@first else unknown

if $Object.kind is l9100:
    $Object.mirror_directions is [left, up, down]
    $Object.x is canvas_width - $Object.x@first - $Object.width@first
    $Object.y is canvas_height - $Object.y@first - $Object.height@first
    $Object.width is 2 * ($Object.x@first + $Object.width@first)
    $Object.height is 2 * canvas_height + $Object.height@first
    $Object.orientation is 0
    $Object.volume is 6 * $Object.volume@first
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kinds.** The statement is that of `46442a0e`, word for word. An object that
  ends on its canvas is `l9100`, a single shape, and any other object is
  `unknown`.
- **Why the place decides.** An object that ends on its canvas lies on one side
  of each of the three mirror lines, so its copies share no cell. An object that
  is measured correctly always ends there. The worker also tried a narrower
  condition, a figure that reaches the right and the bottom edge. It fits the
  training pairs too, but leaves 19 of the 63 figures that such a grid can hold
  undrawn.
- **Transformation.** The output state is that of the figure which the six
  copies form. `mirror_directions` names the sides on which mirror images join
  the original, the plural of a property of `4c4377d9`. The copy in the top left
  corner is mirrored both ways, so the free columns right of the figure and the
  free rows below it give the new place. `orientation` becomes 0, because no
  figure of six such copies is a line, a corner, or a chevron. An object of no
  kind gives up its cells and is not drawn.
- **What is new.** Every step of the transformation reads only input values, so
  the steps can stand in any order. In `46442a0e` the place reads the new size
  and has to follow it, because the steps in the body of an `if` run one after
  the other.
- **Validation.** There is no such rule, because an object that is measured
  correctly breaks no assumption of the others.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

No rule of this dataset throws an error. The worker ran the rules on wrong
descriptions of the three figures, and on every division of a figure into
objects that are described by their own cells.

| Descriptions | Number | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- |
| One thing wrong | 94 | 34 | 31 | 29 |
| Every division of the three figures | 19 | 19 | 0 | 0 |

A division does no harm, because the rules mirror every part over the same
edges. They also gave the right output for all 63 figures that a grid of this
size can hold, and for the training figures, turned or not, in every place of
three larger grids, 108 more.

Of the 29 wrong outputs, 19 have only a wrong volume, or none, and 10 a wrong
place or size. The solver's workbench refuses 26 of them by measuring the
figure. The other 3 leave out the volume, which changes no drawing.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 869 programs of the 61
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 4
input states and all 4 output states come out again. So do the stored output
states of all 61 datasets, 637 of 637. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 57th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `46442a0e`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 18:19 | 0 | 0, an exact match | 45.8s | 23 | 308,536 and 3,149 | $0.0037 |
| `further1` | 27-Dec-2026 18:20 | 0 | 0, an exact match | 42.8s | 18 | 197,931 and 2,589 | $0.0037 |
| `further2` | 27-Dec-2026 18:20 | 0 | 0, an exact match | 39.1s | 18 | 185,849 and 1,909 | $0.0023 |
| `further3` | 27-Dec-2026 18:20 | 0 | 0, an exact match | 52.4s | 28 | 443,402 and 3,602 | $0.0044 |
| `further4` | 27-Dec-2026 18:20 | 0 | 0, an exact match | 48.3s | 24 | 312,047 and 2,976 | $0.0053 |
| `further5` | 27-Dec-2026 18:20 | 0 | 0, an exact match | 49.8s | 27 | 380,948 and 3,247 | $0.0047 |

Each run was
`bun --no-env-file run agentic 8d5021e8 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `1893f489` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In every run it used this dataset's rules without a change, and the workbench
refused no call.

The six runs drew 14 synthesized copies, and none of them right. In eight of
them the agent repeated the output of the training pair from which the copy was
made, instead of mirroring the turned figure. The workbench rejected 12 copies
by their size or their number of cells. It validated the ones of `further1` and
`further2`, where the agent had stretched the training output to the width of
the copy's state. In the other four runs all three synthesized pairs were
skipped, and the solver then opened the test input, as its README describes.

All six drawings of the test output were right. The copies are the only drawings
of these runs that no dataset shows, so the runs do not tell whether the model
could draw this figure for a new grid.

## Open items

- **A wrong drawing can pass.** The workbench compares a drawing with the size
  and the volume of its state. Offline, each training pair in turn stood in for
  the test input, and every way to fill the six places was drawn as its output.
  The workbench did not notice 1,582 of the 4,156 wrong drawings.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` hold a drawing to what every training drawing of its kind shows,
    as the record of `46442a0e` suggests. The trait that counts here is the
    place in which the input's cells reappear: where they were, or moved by as
    many grids, or by as many of the object's own sizes, as in every training
    pair. On the training pairs of the datasets it raised no false alarm in 49
    cases, one pair left out at a time. Of the 63 copies drawn in the 143 runs
    since `4c4377d9` it would have flagged 20. All 20 are wrong, and the
    workbench had validated 8 of them, the two above and the six of `4c4377d9`,
    whose record suggests this check as well.
  - A second trait is the same look in a left-right mirror. The two together
    would notice 1,562 of the 1,582 drawings. The mirror raised 2 false alarms
    in 89 cases.
- **A left-out argument goes unnoticed.** The workbench takes a figure without
  its volume to the end.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Fifteen earlier records suggest the same change.
- **The training pairs leave the lower mirror line open.** Every training figure
  reaches the bottom row of its grid, so its own lower end and the grid's give
  the same outputs. The rules take the grid's edge, as the pairs show it for the
  left and the upper line. Every grid also has 2 columns and 3 rows, so the
  pairs do not tell whether the 2 columns and 3 rows of copies follow from its
  size.
- **Quote-free spellings.** This dataset holds no quote. The other 60 hold 71,
  and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
