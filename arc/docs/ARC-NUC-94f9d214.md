# ARC-NUC-94f9d214 -- The Cells Empty in Both Halves

Progress record for ARC training puzzle `94f9d214`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/94f9d214.json`](../data/training/94f9d214.json) |
| Instruction dataset | [`dataset.94f9d214.json`](../dataset/dataset.94f9d214.json): the puzzle's 4 original training pairs and its test pair, 10 instances, two per pair; one rule decides each object's kind from its cells and its holes; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the quantifier `all` of [NUC 62](../../docs/nuc-0062.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; one is suggested, not applied: compare the holes of an object with its cells |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is an 8 by 4 grid, rows by columns, with a green figure in
its upper half and a blue one in its lower half. No wall separates the halves.
The output is one half, 4 by 4 cells. It is red wherever both figures leave
their half empty, and its other cells are empty.

`/arc-dataset` chose this puzzle by default, among the 350 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 32, and no other available puzzle ties
with it. All its training matrices together have 192.

## Gestalt overview

- **Whole grid.** Each input shows two halves of one size, one above the other.
  Each output shows one half with red cells.
- **Figures.** The green figure and the blue one. The cells of a figure need not
  touch.
- **Relations.** The halves match cell by cell when the lower one slides onto
  the upper one.
- **Change.** Both figures disappear, and the space that both leave empty turns
  red. The worker combined every turn and mirror image of either half with each
  of the 16 ways to paint a cell by which figures cover it. Of these 1,024
  explanations only this one gives all four training outputs.
- **World model.** Two objects, the two figures. Two figures that are merged on
  one half, as in `dae9d2b5`, fell short, because merging only adds cells. The
  whole grid as one object gives the training outputs, but its list of holes is
  the grid once more, and its rule states no relation between objects. Each
  figure therefore also lists its holes, but it stays one object.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one of the two figures, with all the cells of its color. It takes the
standard entries without `kind`, and `holes`, the cells of its half that it
leaves empty, each written as `[column, row]` and counted from the grid's
top-left corner:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, holes: list):

$Object.kind is l9100 if $Object.volume@first + $Object.holes.length is canvas_width * canvas_height / 2 else unknown

if $Object.kind is not l9100 and canvas_height % 2 is 0:
    throw 'Object {{$Object.id}} must fill one half of the canvas together with its holes'

if $Object.kind is l9100:
    $Object.holes is $Object.holes@first.map(hole => [hole[0], hole[1] % (canvas_height / 2)])
    $Object.points is $Object.holes.filter(hole => all figure in Object: figure.holes.includes(hole))
    $Object.fill_color is 2
    $Object.x is $Object.points.min(point => point[0])
    $Object.y is $Object.points.min(point => point[1])
    $Object.width is $Object.points.max(point => point[0]) - $Object.x + 1
    $Object.height is $Object.points.max(point => point[1]) - $Object.y + 1
    $Object.volume is $Object.points.length

if $Object.kind is not l9100:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** An object whose cells and holes together make up half of the grid
  is a figure, `l9100`, a single shape as in `fafffa47` and `f2829549`. Any
  other object is `unknown`.
- **Why the holes decide.** The output is made of empty cells, which no measured
  number names. The solver does not measure the list, but the rule holds its
  length against the number of cells, which the solver does measure. With a hole
  too many or too few, a figure is `unknown`.
- **Transformation.** The first statement lays the lower half over the upper
  one. Each figure then becomes the holes that both figures have. Its place, its
  size and its number of cells follow from them, and its color is red. Both
  figures therefore have the same output mask, as in the other two datasets.
- **Validation.** Every object must be a figure. Otherwise it would not be
  drawn, but its holes would still be compared with those of the others. The
  rule refuses nothing on a grid with an odd number of rows, which has no two
  halves, so it spares the solver's synthesized copies.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. In the
first row one thing is wrong with a grid's description. In the second each grid
is divided at random into objects, each described by its own cells:

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 870 | 299 | 391 | 19 | 161 |
| Random divisions, 500 per grid | 2,000 | 1,975 | 25 | 0 | 0 |

Without the validation rule, 204 of the 870 descriptions and 1,625 of the 2,000
divisions would give a wrong output. Of the 161 wrong outputs, 8 leave out a
figure, and 153 list the right number of holes in wrong places. On a training
pair the solver's workbench keeps a check open for 148 of the 161 and for all 19
that draw nothing. In the other 13 a covered cell stands in place of a hole, and
neither the box of the red cells nor their number changes.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 767 programs of the 55
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input masks merge to its input without overlap, its output masks merge to
its output, where the two figures share one mask, and all 10 input states and
all 10 output states come out again. So do the stored output states of all 55
datasets, 560 of 560. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 51st puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `a416b8f3`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 14:21 | 0 | 0, an exact match | 41.7s | 19 | 288,074 and 4,028 | $0.0055 |
| `further1` | 27-Dec-2026 14:22 | 0 | 0, an exact match | 52.9s | 22 | 481,863 and 5,133 | $0.0097 |
| `further2` | 27-Dec-2026 14:22 | 0 | 0, an exact match | 47.5s | 20 | 285,521 and 4,042 | $0.0058 |
| `further3` | 27-Dec-2026 14:22 | 0 | 0, an exact match | 54.4s | 34, 4 refused | 336,036 and 6,202 | $0.0077 |
| `further4` | 27-Dec-2026 14:22 | 0 | 0, an exact match | 57.8s | 28, 5 refused | 484,817 and 6,748 | $0.0062 |
| `further5` | 27-Dec-2026 14:22 | 0 | 0, an exact match | 48.3s | 20 | 330,137 and 4,206 | $0.0070 |

Each run was
`bun --no-env-file run agentic 94f9d214 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `3a7a0874` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
Each time it used the dataset's rules without a change. These leave every
synthesized copy `unknown`, because a synthesized canvas has 9 rows here and so
no two halves. No copy was drawn, and in every run a synthesized pair passed
with nothing to compare. The refused calls are slips of form: `further3` and
`further4` first gave the upper figure's matrix in each training pair 4 rows
instead of 8, and in `further4` a statement for a copy had a syntax error, for
which the solver skipped that pair.

## Open items

- **Misplaced holes go unnoticed on the test input.** The workbench does not
  compare the `holes` of an object with its cells. Offline, each training pair
  in turn stood in for the test input, and a cell that a figure covers took the
  place of one of its holes. In 36 of 48 cases this gave a wrong output, and the
  workbench raised no check.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, compare
    the `holes` of an object with its cells, as the record of `f2829549`
    suggests. The two must not overlap, and together they must fill a rectangle.
    This holds for all 40 objects of the three datasets that have `holes`. It
    would have noticed all 48 cases, and 144 of the 161 wrong outputs above.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 55 datasets hold 67 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
