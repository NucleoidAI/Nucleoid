# ARC-NUC-d23f8c26 -- Only the Middle Column Stays

Progress record for ARC training puzzle `d23f8c26`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/d23f8c26.json`](../data/training/d23f8c26.json) |
| Instruction dataset | [`dataset.d23f8c26.json`](../dataset/dataset.d23f8c26.json): the puzzle's 3 original training pairs and its test pair, 12 instances, three per pair; one rule decides each object's kind from its columns; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the integer range of [NUC 148](../../docs/nuc-0148.md), the membership test of [NUC 97](../../docs/nuc-0097.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the quantifier `any` of [NUC 62](../../docs/nuc-0062.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two are suggested, not applied: refuse an implementation that leaves out a constructor argument, and count a question whose answer is not new as one that brings nothing new |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a square grid, 3 by 3 or 5 by 5, with scattered cells in
several colors. The output keeps the cells of the middle column, with their
places and colors, and clears everything else.

`/arc-dataset` chose this puzzle by default, among the 360 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 25. Among the puzzles that tie with it on
that measure, its training matrices also have the fewest cells in all, 118, as
do those of `f76d97a5`, and it has the lower ID of the two.

## Gestalt overview

- **Whole grid.** Each input is one field of scattered cells. Each output shows
  a single column of them, in the middle of an empty grid.
- **Figures.** Three regions: the left side, the middle column, and the right
  side.
- **Relations.** Only a region's place on the canvas matters: in the middle or
  beside it.
- **Change.** The middle column stays as it is, and both sides vanish.
- **World model.** One object per region. The whole grid as one object fell
  short, because it would have to shrink to its middle column, and nothing that
  is measured on the grid gives that column's height or its number of cells. The
  middle column with everything else as a second object fell short too: the box
  of that second object is always the whole canvas, so its numbers cannot show
  whether it also took a middle cell.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. Every
object takes only the standard entries without `kind`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l3142 if (canvas_width - 1) / 2 not in $Object.x..<$Object.x + $Object.width else l9389 if $Object.width is 1 else unknown

if $Object.kind is unknown and any column in Object: column.kind is l9389:
    throw 'Object {{$Object.id}} must lie in the middle column or beside it'

if $Object.kind is not l9389:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** An object whose columns leave out the middle one is a side,
  `l3142`. One that is the middle column alone is `l9389`, the region that
  stays, as in `b1948b0a` and `d511f180`. One that reaches across the middle
  column stays `unknown`.
- **Why the place decides.** In the first two training pairs another column has
  as many cells as the middle one, so the number of cells does not decide it.
- **Validation.** Where one object is the middle column, no other may reach
  across it, since it could take some of its cells along. The rule spares an
  object without such a neighbor, because the solver's own copies are turned a
  quarter turn, and a turned region may cross the middle without a mistake.
- **Transformation.** Only the middle column keeps its cells.

On a canvas with an even number of columns no column is the middle one, and the
rules would clear everything. No pair shows such a canvas. The
[README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. The first
row has one thing wrong with one object, and the other two divide a grid into
objects in another way, each described by its own numbers:

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 415 | 39 | 269 | 44 | 63 |
| Every division of the first grid | 52 | 26 | 4 | 22 | 0 |
| Random divisions of the other two grids | 1,000 | 514 | 6 | 480 | 0 |

Without the validation rule, 20 of the 52 divisions and 493 of the 1,000 give a
wrong picture. Of the 63 wrong outputs in the first row, 47 come from a wrong or
left-out height or volume of the middle column, 13 from a wrong or left-out row,
and 3 put a side in its place. The solver's workbench measures the objects
itself and refuses 54 of the 63. The other 9 leave out the row, the height, or
the volume.

### Checks

The dataset brought one new form to the [dataset grammar](../arc.ebnf): a
membership test with an integer range. `relational` now also reads
`'not' 'in' range`, and `range` is the new rule `additive '..<' additive`. A
throwaway recognizer derives all 613 programs of the 45 datasets from it, and at
least one of them needs each alternative, optional part, and repetition of its
syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script
of its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 12
input states and all 12 output states come out again. So do the stored output
states of all 45 datasets, 453 of 453. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 41st puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `a79310a0`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 07:08 | 0 | 0, an exact match | 38.0s | 21 | 348,672 and 3,499 | $0.0083 |
| `further1` | 27-Dec-2026 07:09 | 0 | 0, an exact match | 85.6s | 38, 10 refused | 857,753 and 14,721 | $0.0175 |
| `further2` | 27-Dec-2026 07:09 | 0 | 0, an exact match | 105.6s | 82, 1 refused | 2,066,143 and 11,470 | $0.0219 |
| `further3` | 27-Dec-2026 07:09 | 0 | 0, an exact match | 79.0s | 19, 1 refused | 310,528 and 4,853 | $0.0059 |
| `further4` | 27-Dec-2026 07:09 | 0 | 0, an exact match | 220.2s | 25, 1 refused | 1,316,574 and 70,085 | $0.0323 |
| `further5` | 27-Dec-2026 07:09 | 0 | 0, an exact match | 60.4s | 23, 3 refused | 461,214 and 6,241 | $0.0096 |

Each run was
`bun --no-env-file run agentic d23f8c26 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `d0b5fdd7` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In `further1` the validation rule refused one description of the test input,
with an object that did not lie in the middle column or beside it. The agent
then described the input again.

## Open items

- **A left-out argument goes unnoticed.** The workbench compares only numbers,
  so a property that is `null` is never compared.
  - Suggested, not applied: in
    `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` refuse an
    implementation that leaves out a constructor argument. Five earlier records
    suggest the same change.
- **Questions that bring nothing new.** In `further2` the agent asked the
  `components` tool the same question with `gap` from 1 to 30 and again from 1
  to 21, and every answer was the same. The solver starts a run over after five
  calls that bring nothing new, but it takes a call for new when its arguments
  are new.
  - Suggested, not applied: in `count` of
    `arc/agentic/src/workbench/workbench.ts`, compare a call's answer instead of
    its arguments.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 45 datasets hold 59 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
