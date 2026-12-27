# ARC-NUC-8e5a5113 -- A Quarter Turn per Panel

Progress record for ARC training puzzle `8e5a5113`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/8e5a5113.json`](../data/training/8e5a5113.json) |
| Instruction dataset | [`dataset.8e5a5113.json`](../dataset/dataset.8e5a5113.json): the puzzle's 3 original training pairs and its test pair, 12 instances, three per pair; one rule decides each object's kind from its place, its box and its volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the integer range of [NUC 148](../../docs/nuc-0148.md), the count description of [NUC 235](../../docs/nuc-0235.md), the quantifier `any` of [NUC 62](../../docs/nuc-0062.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two are suggested, not applied: refuse rules in which a kind has the same name as an object that a rule binds, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a 3 by 11 grid, rows by columns. Two gray walls divide
it into three square panels. A picture of three colors fills the first panel,
and the other two are empty. The output shows the picture in every panel: as it
is in the first, a quarter turn clockwise in the second, and a half turn in the
third.

`/arc-dataset` chose this puzzle by default, among the 349 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 33. Of the available puzzles with that
count, its training matrices have the fewest in total, 198.

## Gestalt overview

- **Whole grid.** Each input shows three square panels with a wall between them,
  the first filled and the others empty. In each output all three are filled.
- **Figures.** The picture and the two walls.
- **Relations.** The panels are of one size. Each picture of an output is the
  one before it, turned a quarter clockwise.
- **Change.** The picture is repeated across the grid, and the walls stay as
  they are. Of the 64 ways to fill the two empty panels with a turn or a mirror
  image of the picture, only this one gives all three training outputs.
- **World model.** Three objects, the picture and the two walls. The whole grid
  as one object fell short, because its walls stay as they are while its picture
  is repeated and turned. The empty panels have no cells, so they are no
  objects. The walls stand for them, since each wall opens one more panel.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is the picture, with all its cells, or one of the two walls. It takes the
standard entries without `kind`, and nothing else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if $Object.x is 0 and $Object.width@first is canvas_height and $Object.height is canvas_height else l8001 if $Object.x % (canvas_height + 1) is canvas_height and $Object.width@first is 1 and $Object.volume@first is canvas_height else unknown

if $Object.kind is not l9100 and $Object.kind is not l8001 and any other in Object: other.kind is not unknown:
    throw 'Object {{$Object.id}} must be the picture in the first panel or a wall between two panels'

if $Object.kind is l9100:
    $Object.orientations is (0..=count wall in Object: wall.kind is l8001).map(turn => 90 * turn)
    $Object.width is canvas_width
    $Object.volume is $Object.volume@first * $Object.orientations.length

if $Object.kind is not l9100 and $Object.kind is not l8001:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** An object whose box is the first panel, a square as high as the
  canvas, is the picture, `l9100`, a single shape as in `a416b8f3`. One that is
  one column wide, as tall as the canvas, and right after a panel is a wall,
  `l8001`, a line as in `f2829549`. Any other object is `unknown`.
- **Why the wall's column counts.** The first column of the second training
  picture has one color, and with it the width and the volume of a wall. Only
  its place tells it from one.
- **Transformation.** The picture becomes the row of all its copies.
  `orientations` says how each of them stands, one entry per panel, each a
  quarter turn further than the one before. The number of panels follows from
  the walls. The row is as wide as the canvas and has the cells of all copies.
  The walls stay as they are, and any other object gives up its cells.
- **Validation.** Every object must be the picture or a wall in its place. The
  walls give the number of copies, so two walls described as one object would
  leave the row short. The rule refuses nothing where no object fits the canvas,
  so it spares the solver's synthesized copies.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. In the
first row one thing is wrong with a grid's description. In the second each grid
is divided at random into objects, each described by its own cells:

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 603 | 366 | 105 | 6 | 126 |
| Random divisions, 500 per grid | 1,500 | 191 | 0 | 1,309 | 0 |

Without the validation rule, 492 of the 603 descriptions and 191 of the 1,500
divisions would give a wrong output. Of the 126 wrong outputs the solver's
workbench refuses 87 by measuring the objects. Its checks on a training pair
notice 21 more, which leave out an object or describe a wall twice. The other 18
leave out an argument. It refuses a missing `y` on the test input. A wall's
missing height or the picture's missing volume changes no drawing.

### Checks

The dataset brought two new forms to the [dataset grammar](../arc.ebnf), the
inclusive range `..=` and a range in parentheses: `range` now also reads
`'..='`, and the parentheses in `primary` now also take a `range`. A throwaway
recognizer derives all 784 programs of the 56 datasets from the grammar, and at
least one of them needs each alternative, optional part, and repetition of its
syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 12
input states and all 12 output states come out again. So do the stored output
states of all 56 datasets, 572 of 572. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 52nd puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `94f9d214`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 14:57 | 0 | 0, an exact match | 72.6s | 22, 3 refused | 288,840 and 7,741 | $0.0067 |
| `further1` | 27-Dec-2026 14:58 | 0 | 0, an exact match | 116.4s | 38, 13 refused | 723,392 and 12,265 | $0.0120 |
| `further2` | 27-Dec-2026 14:58 | 0 | 0, an exact match | 80.1s | 19 | 237,843 and 4,149 | $0.0052 |
| `further3` | 27-Dec-2026 14:58 | 0 | 0, an exact match | 98.9s | 21 | 286,542 and 7,019 | $0.0053 |
| `further4` | 27-Dec-2026 14:58 | 0 | 0, an exact match | 85.5s | 17 | 225,872 and 4,078 | $0.0046 |
| `further5` | 27-Dec-2026 14:58 | 0 | 0, an exact match | 77.9s | 18 | 220,603 and 4,107 | $0.0044 |

Each run was
`bun --no-env-file run agentic 8e5a5113 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `041489de` (`nucleoid 1.0.0`), and no dataset changed
during them. The dataset grammar did not have its new form yet. The solver
offers its model every instruction dataset, this one with its annotated test
pair included, as the ARC instructions intend at this stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In five of them it used this dataset's rules without a change. These leave every
synthesized copy `unknown`, so no copy was drawn, and a synthesized pair passed
with nothing to compare. In `run` the agent first described the objects of the
three training pairs without having defined any rules, and the workbench refused
these three calls.

`further1` ended right although its rules were wrong. The agent named the kinds
`picture` and `wall`. The rule that counts the walls also binds each of them as
`wall`, so `wall.kind is wall` compared a kind with the object itself, and the
count was 0. The workbench reported a wrong volume in all three training pairs.
The agent then changed only the rule for the volume, and the workbench refused
13 of its calls, most of them repeats. When its tries were used up, the solver
went on to the test input with the first of these rules, which described one
picture instead of three. The agent drew all three all the same. The workbench
raised `drawing_mismatch` against the drawing, and the drawing was right.

## Open items

- **A kind can have the name of a bound object.** The workbench's `define` runs
  the rules without any object, so it does not notice such a clash. Offline,
  this dataset's rules with the kinds renamed to `picture` and `wall` count no
  wall in any training pair. With another name for the bound object they give
  the right states. Two runs of `3618c87e` hit the same clash.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `define` refuse rules in which a kind has the same name as an object
    that a rule binds. The record of `3618c87e` suggests the same change.
- **A left-out argument goes unnoticed.** The workbench takes a wall without its
  height, or the picture without its volume, to the end.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Eleven earlier records suggest the same change.
- **Every grid has three panels.** The pairs do not show what a fourth panel
  would hold. The rules would turn the picture by another quarter there.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 56 datasets hold 68 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
