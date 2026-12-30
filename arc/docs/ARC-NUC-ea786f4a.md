# ARC-NUC-ea786f4a -- Open the Hole along Its Diagonals

Progress record for ARC training puzzle `ea786f4a`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/ea786f4a.json`](../data/training/ea786f4a.json) |
| Instruction dataset | [`dataset.ea786f4a.json`](../dataset/dataset.ea786f4a.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one plate per pair; the rules open the plate's hole along both diagonals; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the plural description of [NUC 228](../../docs/nuc-0228.md), the integer ranges of [NUC 148](../../docs/nuc-0148.md), the quantifier of [NUC 62](../../docs/nuc-0062.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two are suggested, not applied: refuse an empty drawing of an object that has cells, and compare a list of places in a description with the grid |
| Solver runs | 11 local runs of `agentic` on 30-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 30-Dec-2026 |

## Puzzle

Each training input is a full square of one color with a single empty cell in
its center. In the output, both diagonals through this cell are empty as well,
from corner to corner. Every other cell stays as it is, and the grid keeps its
size.

`/arc-dataset` chose this puzzle by default, among the 320 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 49, like that of others, and among those
its training matrices have the fewest cells in all, 166.

## Gestalt overview

- **Whole grid.** An input shows a plain square plate with a small hole in its
  middle. An output shows the same plate, crossed out by an empty X.
- **Figures.** The plate is seen first, then the hole in it. The four triangles
  of an output are only what the X leaves of the plate.
- **Relations.** The plate reaches all four edges of the grid. The hole is
  equally far from all of them, and the arms of the X cross there.
- **Change.** Nothing moves and nothing changes its color. The hole opens along
  both diagonals, from 1 empty cell to 5, 9, and 13.
- **World model.** The one object is the whole plate, the figure seen first. The
  hole has no cell, so it is a property of the plate. Nothing finer is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. Each
pair has one object, the plate. Besides the six standard entries the class takes
`holes`, the places of the empty cells in the plate's box:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, holes: list):

$Object.kind is l9100 if $Object.holes@first.length is 1 and $Object.volume@first + 1 is $Object.width * $Object.height else unknown

if $Object.kind is not l9100:
    throw 'Object {{$Object.id}} must be a whole plate, full but for the one cell in its holes'

if $Object.kind is l9100:
    $Object.holes is (those row in $Object.y..<$Object.y + $Object.height, column in $Object.x..<$Object.x + $Object.width: any hole in $Object.holes@first: Math.abs(column - hole[0]) is Math.abs(row - hole[1])).map(cell => [cell.column, cell.row])
    $Object.volume is $Object.width * $Object.height - $Object.holes.length
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** A plate, `l9100`, is a box that is full but for one cell. Anything
  else is `unknown`.
- **Validation.** Every object must be such a plate. A part of a plate rarely
  is one. A second hole is refused too, because the cuts through two holes can
  take a whole edge off the plate, and its box would then be smaller than the
  state says.
- **Change.** A cell goes when it lies as many columns as rows from the hole.
  The new list names all these places, and the volume is what they leave of the
  box. Both states so describe the plate alike, and whoever draws the output
  needs only its state and its color.
- **Quotes.** The message of the validation rule is the only one. Accepted
  Nucleoid cannot do without it.

This is the first of the datasets whose rules call `Math.abs`. The
[README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

The worker tried 1,785 ways for the hole to open: every set of the eight
directions, each with seven lengths. Five give all three outputs. All five are
the four diagonals together, up to the edge or for at most 3, 4, 5, or 6 cells.

The diagonals themselves can be read in five ways: through the hole, from the
plate's top corners, as the corners of every ring, as straight lines from the
hole to the corners, or through the middle of the plate. In the training pairs
they are the same, because every plate is square and has its hole in the center.
The rules take the diagonals through the hole, up to the edge of the plate. This
needs neither a square nor a central hole. On all 729 plates of 2 to 7 rows and
columns with one hole anywhere, the cuts then cross in the hole and the box
keeps its size. The cuts from the top corners would miss the hole on 490 of
them.

### What the worker compared

| Formulation | Result |
| --- | --- |
| Every hole opens along its diagonals, and a plate has one hole | taken |
| The hole must also lie in the center | refuses every wrong place of the hole, but the rules do not need the center, and `holes` would only repeat what the box says |
| Any number of holes, and one object per grid | refuses two whole plates side by side, which the taken rules cut correctly in 60 of 60 cases |
| Any number of holes but none | 124 of 548 divisions draw a wrong picture, instead of 2 |
| No validation rule | 161 of 548 divisions draw a wrong picture |
| One place `hole` in the class, and the list `holes` from the rules | shorter, but the two states would no longer describe the plate alike |
| No hole in the class, only the diagonals of the square | shorter by one property, but it works only for squares, and nothing says where the hole is |

### What the rules do with other input

Each of the 434 descriptions has one thing wrong. The rules refuse 264 of them,
and 39 still give the right output. Of the other 131 the solver would notice 27.
The last 104 all give the hole another place or another form, which the solver
does not measure.

Of 548 divisions of the training grids the rules refuse 543. Three of the others
are the whole plates. The last two cut a plate into corners of three cells, and
each corner is a small plate with a hole of its own.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff. All orders of the three rules and the
object give the same states.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 4 input states and all 4 output states come out again, and so do the
stored input and output states of all 85 datasets, 871 of 871 each. No hint was
given.

The [dataset grammar](../arc.ebnf) already covers the dataset and did not
change. All 1,196 programs of the 85 datasets derive from it.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 81st puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `a740d043`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 30-Dec-2026 01:01 | 0 | 0, an exact match | 98.3s | 23, 1 refused | 357,699 and 3,776 | $0.0129 |
| `further1` | 30-Dec-2026 01:05 | 0 | 0, an exact match | 103.8s | 22 | 330,369 and 2,991 | $0.0067 |
| `further2` | 30-Dec-2026 01:03 | 0 | 0, an exact match | 110.7s | 23, 1 refused | 358,370 and 3,776 | $0.0097 |
| `further3` | 30-Dec-2026 01:10 | 0 | 0, an exact match | 102.6s | 25, 3 refused | 390,911 and 3,438 | $0.0105 |
| `further4` | 30-Dec-2026 01:11 | 0 | 0, an exact match | 95.0s | 24, 2 refused | 375,116 and 3,619 | $0.0065 |
| `further5` | 30-Dec-2026 01:12 | 0 | 0, an exact match | 84.5s | 23, 1 refused | 347,719 and 2,929 | $0.0071 |
| `further6` | 30-Dec-2026 01:13 | 0 | 0, an exact match | 122.3s | 23, 4 refused | 360,050 and 6,143 | $0.0085 |
| `further7` | 30-Dec-2026 01:15 | 0 | 0, an exact match | 100.1s | 21, 1 refused | 278,225 and 2,769 | $0.0072 |
| `further8` | 30-Dec-2026 01:17 | 0 | 0, an exact match | 107.4s | 22 | 327,343 and 2,974 | $0.0106 |
| `further9` | 30-Dec-2026 01:19 | 0 | 0, an exact match | 114.8s | 24, 2 refused | 410,870 and 4,123 | $0.0088 |
| `further10` | 30-Dec-2026 01:21 | 0 | 0, an exact match | 95.7s | 22, 2 refused | 344,241 and 3,472 | $0.0084 |

Each run was
`bun --no-env-file run agentic ea786f4a --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `a52547c8` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

All eleven runs ended with this dataset's rules and class, apart from the name
of the kind. Ten took them over at once. `further6` first cut every second cell,
like a checkerboard. That gives the right output for the smallest plate only, so
the second and the third pair failed, and the agent corrected the rule. In every
run the test plate is described, transformed, and drawn as the rules say. The
workbench refused 17 of 252 calls.

**Practice went badly.** A practice copy is a training plate that is moved by a
cell and turned, so no example describes it. The runs made 29 such copies, and
the solver accepted only 3 of the drawings. In eight runs all three practice
pairs failed, and the solver then opened the test input all the same.

- **The hole kept its old place in 18 copies.** The plate had moved, but the
  agent named the hole's place in the training grid. The rules then cut the
  plate through a wrong cell, and none of these drawings was accepted. In
  `further3` two of them show the right picture, but it does not fit the wrong
  state.
- **17 drawings were empty,** those of 11 of these 18 copies and of 6 of the 11
  copies with a correct description. Their states name 6 to 38 cells.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **An empty drawing uses up a practice pair.** Each pair gets one attempt, and
  an empty grid counts as one.
  - Suggested, not applied, as in the record of
    [`93b581b8`](ARC-NUC-93b581b8.md): in
    `arc/agentic/src/workbench/tools/composition.ts`, let `renderCopy` refuse an
    empty drawing without counting it when the volume in the state is above 0.
  - In the 209 runs of this command so far that reached the model, 72 of 304
    practice drawings were empty although their state has cells. They come from
    eight of the nineteen puzzles. After an empty drawing the next one was empty
    again in 40 of 51 cases, so the agent does not leave the mistake behind by
    itself.
  - Whether a refusal helps is not known. The agent drew only four of the 72
    copies a second time, and one of these drawings fits its state.
- **The solver does not measure lists in a description.** So it noticed none of
  the 18 wrong places before the drawing.
  - Suggested, not applied, as in the record of
    [`f9012d9b`](ARC-NUC-f9012d9b.md): in
    `arc/agentic/src/workbench/findings.ts`, let `misdescribed` compare a list
    of places with the object's cells or with the empty cells of its box,
    whichever fits every training object.
  - This puzzle adds one point. All training plates start at the grid's corner,
    so a place counted from the grid and one counted from the plate are the
    same. Where both fit, the check should count from the grid, as `x` and `y`
    do. It then finds all 80 wrong lists among the 137 practice copies with a
    list so far, instead of 61. It accepts all 132 lists of test objects. In the
    datasets it raises the same 2 false alarms, now in 54 lists.
- **A hole beside its real place.** On a test input no rule and no check of the
  solver refuses it, and the drawing would then fit its wrong state. All eleven
  runs named the right place.
- **Plates that are not square, or with a hole elsewhere.** No training pair
  shows one, so the choice of the diagonals through the hole stays a choice.
- **Quote-free spellings.** This dataset holds one quote, the message of its
  validation rule. The 85 datasets hold 83 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
