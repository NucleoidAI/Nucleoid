# ARC-NUC-1b2d62fb -- The Cells Empty on Both Sides of the Wall

Progress record for ARC training puzzle `1b2d62fb`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/1b2d62fb.json`](../data/training/1b2d62fb.json) |
| Instruction dataset | [`dataset.1b2d62fb.json`](../dataset/dataset.1b2d62fb.json): the puzzle's 5 original training pairs and its test pair, 18 instances, three per pair; one rule decides each object's kind from its cells, its holes and its width; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the membership test of [NUC 97](../../docs/nuc-0097.md), the plural description of [NUC 228](../../docs/nuc-0228.md), the quantifier guard of [NUC 206](../../docs/nuc-0206.md), the quantifiers of [NUC 62](../../docs/nuc-0062.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; one is suggested, not applied: compare the holes of an object with its cells |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input shows two panels of 5 rows and 3 columns on either side of
a wall, with a figure of one color in each. The output is one panel. It is
filled, in another color, wherever both figures leave their panel empty.

`/arc-dataset` chose this puzzle by default, among the 346 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 35. No other available puzzle has as few.

## Gestalt overview

- **Whole grid.** Each input shows two equal panels with a wall between them.
  Each output shows a single panel.
- **Figures.** One figure in each panel, with all its cells whether they touch
  or not, and the wall.
- **Relations.** The two panels have one size, so every place in one has a
  counterpart in the other.
- **Change.** One panel slides over the other, and only the space that both
  figures leave empty remains, in another color. There are 256 ways to combine
  the panels as they lie, mirrored or turned by a half, with any choice of which
  cells to fill. Only this one gives all five training outputs, and no other
  gives more than one.
- **World model.** Three objects, the two figures and the wall. The whole grid
  as one object also gives the training outputs, but its list of empty cells is
  the grid once more, and its rule relates no objects to each other. The output
  is made of empty cells, so each figure also lists its holes, but it stays one
  object.

## Dataset

The dataset holds the five original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one of the two figures, with all its cells, or the wall. It takes the
standard entries without `kind`, and `holes`, the `[column, row]` places of the
cells that a figure leaves empty in its panel, counted from the corner of the
grid:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, holes: list):

$Object.kind is l9100 if $Object.volume@first + $Object.holes.length is (canvas_width - 1) / 2 * canvas_height else l8001 if $Object.width@first is 1 and $Object.volume@first is canvas_height else unknown

if $Object.kind is not l9100 and $Object.kind is not l8001 and any other in Object: other.kind is not unknown:
    throw 'Object {{$Object.id}} must be the wall or fill a panel together with its holes'

if $Object.kind is l9100:
    $Object.holes is $Object.holes@first.map(hole => [hole[0] % ((canvas_width + 1) / 2), hole[1]])
    $Object.points is those hole in $Object.holes: all figure in Object if figure.kind is l9100: hole in figure.holes
    $Object.fill_color is 8
    $Object.x is $Object.points.min(point => point[0])
    $Object.y is $Object.points.min(point => point[1])
    $Object.width is $Object.points.max(point => point[0]) - $Object.x + 1
    $Object.height is $Object.points.max(point => point[1]) - $Object.y + 1
    $Object.volume is $Object.points.length
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** An object whose cells and holes together fill one panel is a
  figure, `l9100`, a single shape. One that is one column wide and as high as
  the canvas is the wall, `l8001`, a line. Any other object is `unknown`. The
  rule is that of `f2829549`, whose grids are built the same way.
- **Why the holes decide.** The output is made of empty cells, which no measured
  number holds. The solver measures an object's volume, so a hole too many or
  too few contradicts it.
- **Validation.** Every object must be the wall or a figure that fills its panel
  with its holes. Any other object would drop out unnoticed, and the holes of
  the other figure would become the output. The rule refuses nothing where no
  object fits the canvas, so it spares the solver's synthesized copies.
- **Transformation.** The holes of the right figure move left by a panel and the
  wall. Each figure then becomes the holes that every figure has, and its place,
  its box and its volume follow from them. Every other object gives up its
  cells.
- **What is new.** `f2829549` counts the holes from the corner of each panel.
  Its rules would also fit a right panel that folds over the wall. Here the
  places are counted from the corner of the grid, and the rules say that the
  panel slides. The shared space is one sentence,
  `those hole in …: all figure in …`, where the earlier datasets put a `filter`
  and `includes` inside another `filter`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. In the
first row one thing is wrong with a grid's description. In the second each grid
is divided at random into objects, each described by its own cells:

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 1,254 | 524 | 598 | 19 | 113 |
| Random divisions, 500 per grid | 2,500 | 1,971 | 0 | 529 | 0 |

Without the validation rule, 466 of the 1,254 descriptions and 1,961 of the
2,500 divisions would give a wrong output. The solver's measuring accepts 218 of
the 524 refused descriptions, so only the rules refuse them. Of the 113 wrong
outputs, 9 leave out a figure, and 104 list as many holes as they should, but in
wrong places. On a training pair the checks of the solver's workbench notice all
but 3 of the 132 descriptions with a wrong output or none.

### Checks

The dataset brought four new forms to the [dataset grammar](../arc.ebnf): `else`
after a class-level `if`, the guard `if` of a quantifier, `those … in …: …`, and
`in` with a list. `ifStmt` now takes an `elseClause`, `quantified` a
`quantifierGuard`, `primary` a `pluralDescription`, and `relational` the
operator `in`. A throwaway recognizer derives all 855 programs of the 59
datasets from the grammar, and at least one of them needs each alternative,
optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input masks merge to its input without overlap and its output masks to
its output, where both figures draw the same space, and all 18 input states and
all 18 output states come out again. So do the stored output states of all 59
datasets, 629 of 629. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 55th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `bc1d5164`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 17:14 | 0 | 0, an exact match | 41.3s | 21, 1 refused | 418,493 and 5,670 | $0.0057 |
| `further1` | 27-Dec-2026 17:15 | 0 | 0, an exact match | 98.2s | 26, 1 refused | 479,650 and 6,362 | $0.0081 |
| `further2` | 27-Dec-2026 17:15 | 0 | 0, an exact match | 188.4s | 52, 15 refused | 1,063,273 and 18,403 | $0.0174 |
| `further3` | 27-Dec-2026 17:15 | 0 | 0, an exact match | 94.0s | 19 | 351,845 and 10,045 | $0.0074 |
| `further4` | 27-Dec-2026 17:15 | 0 | 0, an exact match | 128.9s | 33, 7 refused | 966,887 and 16,845 | $0.0156 |
| `further5` | 27-Dec-2026 17:15 | 0 | 0, an exact match | 85.7s | 21 | 345,550 and 7,704 | $0.0062 |

Each run was
`bun --no-env-file run agentic 1b2d62fb --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `4ba0a5a7` (`nucleoid 1.0.0`), and no dataset changed
during them. The dataset grammar did not have its new forms yet. The solver
offers its model every instruction dataset, this one with its annotated test
pair included, as the ARC instructions intend at this stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In every run it used this dataset's rules without a change. These leave every
synthesized copy `unknown`, so no copy was drawn, and a synthesized pair passed
with nothing to compare.

In `further2` and `further4` the agent gave wrong lists of holes for the test
input. The validation rule refused such a description once in `further2` and
twice in `further4`, because its cells and holes did not fill a panel. In
`further2` the agent then changed the volume to fit the list, and repeated its
rules until its tries were used up. The solver started it over, and it got the
list right. In `further4` the agent had taken a figure's own cells for its
holes. One later list had the right number of holes in wrong places, and no
check noticed it. The agent found this itself when it compared its output with
the dataset's annotated test pair, and corrected the list.

In `further1` the workbench raised `drawing_mismatch` against both drawings of
the test output, and the agent drew them again.

## Open items

- **Misplaced holes go unnoticed on the test input.** The workbench does not
  compare the `holes` of an object with its cells. Offline, each training pair
  in turn stood in for the test input, and a cell that a figure covers took the
  place of one of its holes. In 43 of 60 cases this gave a wrong output, and the
  workbench raised no check.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, compare
    the `holes` of an object with its cells, as the records of `f2829549` and
    `94f9d214` suggest. The two must not overlap, and together they must fill a
    rectangle. This holds for all 58 objects of the four datasets that have
    `holes`. It would have noticed all 60 cases, and 109 of the 132 descriptions
    above with a wrong output or none. In the runs it would have noticed all six
    wrong lists that the workbench accepted, and it fits the other 297, those in
    the runs of the two earlier puzzles included.
- **A shorter spelling for three older datasets.** The sentence with `those` can
  replace the filter in the rule for `points` of `fafffa47`, `f2829549` and
  `94f9d214`. It gives the same states there. This round left them as they are.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 59 datasets hold 71 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
