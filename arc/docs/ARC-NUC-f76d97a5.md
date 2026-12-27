# ARC-NUC-f76d97a5 -- The Figure Takes the Color of Its Ground

Progress record for ARC training puzzle `f76d97a5`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/f76d97a5.json`](../data/training/f76d97a5.json) |
| Instruction dataset | [`dataset.f76d97a5.json`](../dataset/dataset.f76d97a5.json): the puzzle's 3 original training pairs and its test pair, 8 instances, two per pair; one rule decides each object's kind from its color; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the definite description of [NUC 198](../../docs/nuc-0198.md), the counting quantifiers of [NUC 176](../../docs/nuc-0176.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two are suggested, not applied: refuse an implementation that leaves out a constructor argument, and compare the color that the rules give an object with the cells that it is drawn in |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input shows a gray figure on a ground of one other color, and the
two fill the canvas, 3 by 3 or 5 by 5. The output shows the figure alone, in the
color of its ground.

`/arc-dataset` chose this puzzle by default, among the 359 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 25, and among the puzzles that tie with it
on that measure, its training matrices have the fewest cells in all, 118.

## Gestalt overview

- **Whole grid.** Each input is filled with two colors. Each output shows one
  figure on an otherwise empty canvas.
- **Figures.** A gray figure, such as the plus sign of the first pair, and the
  ground around it.
- **Relations.** The figure lies on the ground, and the two together fill the
  canvas.
- **Change.** The figure takes the color of its ground, and the ground
  disappears.
- **World model.** Two objects per grid, the figure and the ground, each with
  all the cells of its color. The whole grid as one object fell short, because
  it would have to shrink to the cells of its figure, and nothing that is
  measured on the grid gives their number. The second and the third training
  grid both have 25 cells in a 5 by 5 box, but their figures have 10 and 7.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is all the cells of one color, whether or not they touch. It takes the
standard entries without `kind`, and its `color`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l3397 if $Object.color@first is 5 else l3652 if $Object.color@first > 0 else unknown

if $Object.kind is l3652 and not exactly 1 ground in Object: ground.kind is l3652:
    throw 'Ground {{$Object.id}} must be the only ground on its canvas'

if $Object.kind is l3397:
    $Object.color is (the ground in Object: ground.kind is l3652).color

if $Object.kind is not l3397:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** The object in color 5 is the figure, `l3397`, the region that is
  repainted, as in `b1948b0a` and `d511f180`. An object in any other color is a
  ground, `l3652`, a new kind. An object in color 0 stays `unknown`.
- **Why the color decides.** Nothing else tells the two regions apart in every
  training pair. The figure is the larger region in the first pair and the
  smaller one in the others. It holds the first cell of the canvas only in the
  second pair, and in the first two pairs both regions have the whole canvas as
  their box.
- **Transformation.** Each training pair has a ground of another color, so no
  rule can name the figure's new color. The figure takes it from the one object
  that is a ground. Every object but the figure is cleared.
- **Validation.** With more than one ground, `the` gives `null`, and the figure
  would lose its color. So a ground must be the only one on its canvas. The rule
  also refuses a ground in parts, such as the four corners of the first training
  grid as four objects. `Object.find` would accept those, but it would pick an
  arbitrary color if the grounds had two.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. The first
row has one thing wrong with a grid's description. The other two divide a grid
into objects of one color each in another way, each described by its own
numbers:

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 336 | 32 | 161 | 15 | 128 |
| Every one-color division of the first grid | 780 | 728 | 52 | 0 | 0 |
| Random one-color divisions of the other two grids | 1,000 | 648 | 352 | 0 | 0 |

Without the validation rule, all 1,376 refused divisions leave the figure
without a color. Of the 128 wrong outputs in the first row, 62 give the figure a
wrong size, 27 a wrong place or none, 24 a wrong color, and 15 no color. The
solver's workbench measures the objects itself and refuses 107 of the 128. For 3
more, which leave out the ground, it keeps a check open. The other 18 leave out
one argument of an implementation.

### Checks

The dataset brought one new form to the [dataset grammar](../arc.ebnf), the
definite description. `primary` now also reads `definiteDescription`, which is
`'the' NAME 'in' expression ':' expression`. A throwaway recognizer derives all
626 programs of the 46 datasets from the grammar, and at least one of them needs
each alternative, optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script
of its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 8
input states and all 8 output states come out again. So do the stored output
states of all 46 datasets, 461 of 461. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 42nd puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `d23f8c26`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 07:38 | 0 | 0, an exact match | 39.4s | 19 | 267,854 and 2,460 | $0.0038 |
| `further1` | 27-Dec-2026 07:39 | 0 | 0, an exact match | 92.4s | 22, 4 refused | 321,696 and 4,584 | $0.0053 |
| `further2` | 27-Dec-2026 07:39 | 0 | 0, an exact match | 65.8s | 20 | 216,879 and 2,469 | $0.0052 |
| `further3` | 27-Dec-2026 07:39 | 0 | 0, an exact match | 85.3s | 17 | 212,917 and 3,050 | $0.0044 |
| `further4` | 27-Dec-2026 07:39 | 0 | 0, an exact match | 58.4s | 17 | 208,564 and 2,377 | $0.0041 |
| `further5` | 27-Dec-2026 07:39 | 0 | 0, an exact match | 58.2s | 16 | 188,519 and 2,580 | $0.0026 |

Each run was
`bun --no-env-file run agentic f76d97a5 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `f0db3bae` (`nucleoid 1.0.0`), and no dataset changed
during them. The dataset grammar did not have its new form yet. The solver
offers its model every instruction dataset, this one with its annotated test
pair included, as the ARC instructions intend at this stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In `further1` it left the condition out of the definite description,
`(the minority in Object).color`, and the workbench refused four such `define`
calls with a syntax error. The agent then read this dataset's rules again and
used them.

## Open items

- **The agent reads the dataset grammar without a new form.** The workbench's
  `grammar` tool returns `arc/arc.ebnf`, and `/arc-dataset` adds a dataset's new
  form to it only after the runs. In `further1` the agent read the grammar after
  its first refusal. The form was not there, and it repeated the mistake three
  times.
  - Suggested, not applied: let `/arc-dataset` bring the grammar up to date
    before its scored run. This changes the command, not the solver.
- **A left-out argument goes unnoticed.** The workbench compares only numbers,
  so a property that is `null` is never compared. Without the ground's color the
  figure has none, and no check of the training pairs notices.
  - Suggested, not applied: in
    `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` refuse an
    implementation that leaves out a constructor argument. Six earlier records
    suggest the same change.
- **No check compares the color that the rules give an object.** Offline, rules
  that painted the figure in color 1 or 7 passed the workbench's checks of all
  three training pairs.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `replay` and `misdrawn` compare a numeric color that the rules changed with
    the drawn cells, as the [record of `d511f180`](ARC-NUC-d511f180.md)
    suggests. All 63 such states in the 46 datasets match their cells, so the
    check would refuse none of them.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 46 datasets hold 60 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
