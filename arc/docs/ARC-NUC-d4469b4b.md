# ARC-NUC-d4469b4b -- A Color Stands for a Figure

Progress record for ARC training puzzle `d4469b4b`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/d4469b4b.json`](../data/training/d4469b4b.json) |
| Instruction dataset | [`dataset.d4469b4b.json`](../dataset/dataset.d4469b4b.json): the puzzle's 7 original training pairs and its two test pairs, 9 instances, one per pair; one rule decides each object's kind from its color; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; two are suggested, not applied: compare a drawing with the training objects that have the same output state, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a 5 by 5 grid with a loose pattern of cells in one
color. The output is a gray 3 by 3 figure that this color stands for: a cross
for blue, a T for red, and a corner at the bottom right for green. The form of
the pattern and its number of cells do not matter.

`/arc-dataset` chose this puzzle by default, among the 357 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 25, and among the puzzles that tie with it
on that measure, its training matrices have the fewest cells in all, 238.

## Gestalt overview

- **Whole grid.** Each input shows scattered cells of one color. Each output
  shows one gray figure that reaches all four edges.
- **Figures.** The pattern as a whole, and the figure, which is one full row and
  one full column of its canvas.
- **Relations.** Each grid holds one pattern, so there is no relation between
  objects. The color of the pattern names the figure.
- **Change.** The whole pattern becomes the figure that its color stands for.
- **World model.** One object per grid, the whole pattern, which is the figure
  seen first. Nothing finer is needed, because no pair ties a piece of a pattern
  to a part of its figure.

## Dataset

The dataset holds the seven original training pairs in source order, followed at
the same level by the puzzle's test pairs, which the same rules annotate. An
object is the whole pattern, all colored cells of its grid, whether or not they
touch. It takes the standard entries without `kind`, and its `color`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l1707 if $Object.color@first is 1 else l6924 if $Object.color@first is 2 else l6747 if $Object.color@first is 3 else unknown

if $Object.kind is not unknown and $Object.kind is not null:
    $Object.x is 0
    $Object.y is 0
    $Object.width is 3
    $Object.height is 3
    $Object.orientation is 135 if $Object.kind is l6747 else 0
    $Object.volume is $Object.width + $Object.height - 1
    $Object.color is 5

if $Object.kind is unknown or $Object.kind is null:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kinds.** A kind names the figure that a pattern becomes: `l1707` is the
  cross, as in `27a28665`, `l6747` a corner, as in the genesis puzzle, and
  `l6924` a T, a new kind. The training pairs show three colors, so a pattern in
  any other color stays `unknown`.
- **Why the color decides.** Nothing else goes with the figure. Three training
  patterns have 9 cells each and become the three different figures. The three
  red patterns differ in form and number of cells, and all become the T.
- **Transformation.** One case draws the figure of every pattern that has one.
  The place, the size and the color are the same for all three figures. The
  number of cells follows from the size, since a full row and a full column
  share one cell. Only the corner has an orientation, 135 for the bottom right.
- **No validation rule.** The rules assume nothing that a correctly measured
  pattern can break. A check for a single object would refuse only descriptions
  that give the right output, because every piece of a pattern has its color and
  becomes the same figure in the same place.
- **Any other object** has no cell in the output, so it is not drawn. The
  conditions also name `null`, the kind of a pattern whose implementation leaves
  the color out.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. The first
row has one thing wrong with a grid's description. The second divides each grid
at random into objects, each described by its own numbers:

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 406 | 0 | 329 | 63 | 14 |
| Random divisions, 500 per grid | 3,500 | 0 | 3,500 | 0 | 0 |

The rules hold no check, so they refuse nothing. They replace every number
without reading it, and only the color counts. The 14 wrong outputs come from
the color of another figure, and 49 of the 63 empty ones from a color without a
figure. The solver's workbench measures the objects itself. It refuses all 63
wrong colors, and it keeps a check open for the other 14, which leave out the
color or the whole pattern.

### Checks

The dataset brought one new form to the [dataset grammar](../arc.ebnf), the
keyword `null`. `primary` now also reads `'null'`, and `RESERVED` holds the
word, so it is no longer a `NAME`. A throwaway recognizer derives all 657
programs of the 48 datasets from the grammar, and at least one of them needs
each alternative, optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 9
input states and all 9 output states come out again. So do the stored output
states of all 48 datasets, 481 of 481. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 44th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `3618c87e`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 09:29 | 0 | 0, an exact match | 48.0s | 19 | 174,605 and 2,564 | $0.0035 |
| `further1` | 27-Dec-2026 09:30 | 0 | 0, an exact match | 70.7s | 22, 1 refused | 218,590 and 3,960 | $0.0035 |
| `further2` | 27-Dec-2026 09:30 | 0 | 0, an exact match | 66.8s | 22 | 238,507 and 2,390 | $0.0033 |
| `further3` | 27-Dec-2026 09:30 | 0 | 0, an exact match | 66.1s | 20 | 186,805 and 2,281 | $0.0032 |
| `further4` | 27-Dec-2026 09:30 | 0 | 0, an exact match | 100.8s | 23 | 210,527 and 2,436 | $0.0036 |
| `further5` | 27-Dec-2026 09:30 | 0 | 0, an exact match | 68.1s | 22 | 191,457 and 2,419 | $0.0031 |

Each run was
`bun --no-env-file run agentic d4469b4b --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `7474cbf5` (`nucleoid 1.0.0`), and no dataset changed
during them. The dataset grammar did not have its new form yet. The solver
offers its model every instruction dataset, this one with its annotated test
pairs included, as the ARC instructions intend at this stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
It used this dataset's rules without a change. The solver predicts only the
first of the two test pairs, so the score covers that one.

## Open items

- **A wrong figure goes unnoticed.** The output states of the cross and the T
  differ only in the kind. The workbench compares a drawing only with training
  objects that have the same input figure, and a new pattern has none. Offline,
  with each training pair in turn as the test input, it raised no check when
  another of the three figures was drawn, and it validated every copy drawn that
  way.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` also compare a drawing with the training objects that have the
    same output state, when at least two of them differ in their input figure
    and all of them show the same output figure. In the 48 datasets, with each
    training pair left out in turn, that was the right figure in all 23 cases.
- **A left-out color goes unnoticed on the test input.** The workbench accepts a
  test object without its color. The rules then draw nothing, and the agent can
  submit the empty output.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Eight earlier records suggest the same change.
- **Quote-free spellings.** This dataset holds no quote. The other 47 hold 62,
  and none has an accepted bare spelling. The Rejected [NUC
  279](../../docs/nuc-0279.md) proposed them.
