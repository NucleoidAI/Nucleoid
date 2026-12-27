# ARC-NUC-bdad9b1f -- Run Both Lines Through the Grid

Progress record for ARC training puzzle `bdad9b1f`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/bdad9b1f.json`](../data/training/bdad9b1f.json) |
| Instruction dataset | [`dataset.bdad9b1f.json`](../dataset/dataset.bdad9b1f.json): the puzzle's 2 original training pairs and its test pair, 6 instances, two per pair; one rule decides a line's kind from its width and height; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the definite description of [NUC 198](../../docs/nuc-0198.md), the counting quantifiers of [NUC 176](../../docs/nuc-0176.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the comparison `is` of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; four are suggested, not applied: check that a drawing keeps the input's cells in place, that it shows a color that the rules add, and that two drawings agree on a cell they share, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a grid of 6 rows and 6 columns with two short lines, a
vertical one of color 8 and a horizontal one of color 2. In the output both
lines run through the whole grid, and the cell where they meet has color 4.

`/arc-dataset` chose this puzzle by default, among the 340 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36. Of the available puzzles with that
count, this one has the fewest cells in total, 144.

## Gestalt overview

- **Whole grid.** Each input shows two short lines at the edges of an empty
  grid. Each output shows a cross that fills the grid's whole width and height.
- **Figures.** Two lines of two cells, one vertical and one horizontal, each in
  one color.
- **Relations.** The lines do not touch in the input. The column of the one and
  the row of the other share exactly one cell.
- **Change.** Each line grows along its own direction until it reaches both
  edges. The cell where they meet takes a third color.
- **World model.** One object per line. The worker started from the whole
  picture as one object. It fell short, because the box around both lines does
  not say in which corner they would meet, or which color each of them has.

## Dataset

The dataset holds the two original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one line with all its cells. It takes the standard entries without
`kind`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l3058 if $Object.height@first is 1 and $Object.width@first > 1 else l8001 if $Object.width@first is 1 and $Object.height@first > 1 else unknown

if not exactly 1 line in Object: line.kind is $Object.kind:
    throw 'Object {{$Object.id}} must be the only one of its kind'

if $Object.kind is l3058:
    $Object.x is 0
    $Object.width is canvas_width

if $Object.kind is l8001:
    $Object.y is 0
    $Object.height is canvas_height

if $Object.kind is l3058 or $Object.kind is l8001:
    $Object.crossing is [(the column in Object: column.kind is l8001).x, (the row in Object: row.kind is l3058).y]
    $Object.crossing_color is 4
    $Object.volume is $Object.width * $Object.height
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** An object one row high and more than one column wide is `l3058`, a
  horizontal line, as in `e9afcf9a`. One that is one column wide and more than
  one row high is `l8001`, a vertical line, as in `1b2d62fb`. Any other object,
  such as a single cell or the whole picture, stays `unknown`, gives up its
  cells, and is not drawn.
- **Why the box decides.** The solver measures the width and the height, so it
  refuses wrong ones. It cannot check the orientation of a line that grows.
- **Validation.** Every object must be the only one of its kind. With two lines
  in one direction, it would be open which of them the other line crosses. The
  rule also refuses two `unknown` objects, as when a line is described cell by
  cell. It does not refuse a line without a partner, because the rules run as
  each object is added, and the first line has no partner yet.
- **Transformation.** The horizontal line starts at the left edge and takes the
  width of the canvas. The vertical one starts at the top and takes its height.
  The crossing is the column of the vertical line and the row of the horizontal
  one. One rule states it for both.
- **What is new.** Both lines know the crossing and draw it, because the pairs
  give no reason to prefer one of them. So the drawings can be laid over each
  other in any order.
- **What the worker compared.** Two other models give the training outputs as
  well: one in which each line lists its crossings with all lines of the other
  kind, and one with a single kind for both lines. Neither refuses any of the
  wrong divisions below: 24 of them would draw nothing, and 4 would give a wrong
  output.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. In the
first row one thing is wrong with a grid's description. In the second the four
colored cells of a grid are divided into objects in every wrong way, and each
object is described by its own cells.

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 238 | 8 | 160 | 2 | 68 |
| Wrong divisions, 14 per grid | 28 | 26 | 0 | 2 | 0 |

Without the validation rule, the 8 refused descriptions and 4 of the 26 refused
divisions would give a wrong output, and the other 22 would draw nothing. Of the
68 wrong outputs, the solver's workbench refuses 52 by measuring the lines and
has an open check for 12. It notices nothing in the other 4, a vertical line
without its `x` and a horizontal one without its `y`.

The rules also draw 300 random grids right, in 76 sizes, whichever line is laid
down last.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 910 programs of the 65
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input masks merge to its input without overlap and its output masks to
its output, where both lines draw the cell in which they meet in the same color,
and all 6 input states and all 6 output states come out again. So do the stored
output states of all 65 datasets, 663 of 663. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 61st puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `d13f3404`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 19:58 | 0 | 0, an exact match | 36.3s | 19 | 291,038 and 2,799 | $0.0061 |
| `further1` | 27-Dec-2026 19:59 | 0 | 0, an exact match | 48.1s | 18 | 258,500 and 3,117 | $0.0062 |
| `further2` | 27-Dec-2026 19:59 | 0 | 0, an exact match | 52.9s | 28, 2 refused | 648,958 and 3,832 | $0.0065 |
| `further3` | 27-Dec-2026 19:59 | 0 | 0, an exact match | 45.2s | 18 | 256,776 and 2,467 | $0.0030 |
| `further4` | 27-Dec-2026 19:59 | 0 | 0, an exact match | 49.3s | 18 | 262,974 and 3,312 | $0.0051 |
| `further5` | 27-Dec-2026 19:59 | 0 | 0, an exact match | 47.7s | 18 | 257,014 and 3,214 | $0.0051 |

Each run was
`bun --no-env-file run agentic bdad9b1f --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `e8481f42` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In five of the six runs the agent used this dataset's rules without a change. In
`further3` it named the kinds `horizontal` and `vertical` and stated the
validation rule twice, with a message for each direction. The workbench refused
two calls, both in `further2`: a description of a test line with four wrong
numbers, and a drawing for a practice pair that had already failed.

The practice copies were the lines of a training pair, moved and turned by a
quarter, so that the line of color 8 lay horizontally. In five runs the agent
drew two of these lines each. All ten drawings were wrong, and the workbench
validated all ten. Three had no crossing, and seven had it in the wrong cell. In
`run`, `further1`, and `further5` the two lines had also swapped their colors,
so that the horizontal one had color 2, as in the training pairs. In `further2`
the agent sent four empty drawings. The workbench rejected them, both practice
pairs failed, and the solver went on without one, as it does when none is left.
The drawings of the test input were right in the end in all six runs.

## Open items

- **A wrong line can pass.** The workbench compares a drawing cell by cell only
  with a training object that has the same output state apart from its place. No
  two lines here have the same crossing, so it checks only their size and
  volume. It validated all ten wrong practice lines above. Offline, each
  training pair in turn stood in for the test input, and it noticed none of 84
  wrong lines: 4 without the crossing, 20 with it in another cell, 28 with it in
  another color, and 32 with the line itself in another color.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, check
    that the input's cells stay in their place with their colors where every
    training drawing of the kind keeps them, as the record of `46442a0e`
    describes, and that a drawing shows a color that the rules add, as the
    record of `f76d97a5` describes. These two find 72 of the 84 lines and nine
    of the ten practice lines.
  - Suggested, not applied: in the same file, report a cell to which two
    drawings of one grid give different colors when the drawings of every
    training pair share cells and agree on them. This finds 52 of the 84 lines
    and all ten practice lines. With the two checks above, it finds all 84. Four
    of the 27 puzzles since `4c4377d9` have such training pairs. In their 24
    runs it would have reported the five practice pairs above, but none of the
    28 other practice pairs, of which one shares cells, and none of the 24 test
    outputs, which all do.
- **A left-out argument goes unnoticed.** The workbench accepts a training line
  without its `x` or `y`. When the rules do not set that number, the line has no
  place.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Nineteen earlier records suggest the same change.
- **Color or direction.** In both training pairs the vertical line has color 8
  and the horizontal one color 2. The pairs do not tell whether a color belongs
  to a line or to its direction. The rules do not mention these colors, and the
  drawings of the dataset keep the color of each line.
- **Other numbers of lines.** Both training pairs show exactly one line in each
  direction. The rules refuse two in one direction and leave a gap in the
  crossing of a line without a partner.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 65 datasets hold 72 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
