# ARC-NUC-a3df8b1e -- Line That Bounces Between the Sides

Progress record for ARC training puzzle `a3df8b1e`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/a3df8b1e.json`](../data/training/a3df8b1e.json) |
| Instruction dataset | [`dataset.a3df8b1e.json`](../dataset/dataset.a3df8b1e.json): the puzzle's 3 original training pairs and its test pair, 4 point instances, one per pair; one rule decides the object's kind from its volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the integer ranges of [NUC 148](../../docs/nuc-0148.md), the distinct values of [NUC 71](../../docs/nuc-0071.md), the prefix operator `min of` from [NUC 75](../../docs/nuc-0075.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; two are suggested, not applied: compare a drawing with a list of places or columns in its output state, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 11 local runs of `agentic` on 29-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 29-Dec-2026 |

## Puzzle

Every training input is an empty grid of 10 rows and 2, 3, or 4 columns with a
single colored cell in its lower left corner. In the output a line climbs from
that cell to the top edge, one row up and one column across at a time. It turns
back at each side edge, like a ball between two walls.

`/arc-dataset` chose this puzzle by default, among the 330 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 40, and it has the fewest cells in total
among the available puzzles with that count, 180. `e179c5f4` has the same
counts and the higher ID.

## Gestalt overview

- **Whole grid.** An empty, tall grid with one cell in its corner becomes a grid
  that a zigzag crosses from bottom to top.
- **Figures.** The point, and the one line in the output.
- **Relations.** The point is the lower end of the line. The line turns at both
  side edges and ends at the top edge.
- **Change.** The point grows into the whole line, in its own color.
- **World model.** One object per grid, the point that becomes the line, so
  nothing finer is needed. A box and a volume do not say where a line turns:
  931,502 figures with one cell in each row share those of the third output. So
  one rule also lists the line's columns.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is the point. It takes the standard entries without `kind`, and nothing
else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l7544 if $Object.volume@first is 1 else unknown

if $Object.kind is l7544:
    $Object.round_trip is (0..<canvas_width).concat((1..<canvas_width - 1).reverse())
    $Object.columns is (0..=$Object.y@first).map(row => $Object.round_trip[($Object.x@first + $Object.y@first - row) % $Object.round_trip.length])
    $Object.x is min of $Object.columns
    $Object.y is 0
    $Object.width is $Object.columns.distinct().length
    $Object.height is $Object.columns.length
    $Object.volume is $Object.height

if $Object.kind is unknown:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** An object of one cell is `l7544`, a single point, as in
  [`99fa7670`](ARC-NUC-99fa7670.md). Any other is `unknown` and leaves no cell.
- **Round trip.** `round_trip` lists the columns of one way across the grid and
  back, `[0, 1, 2, 3, 2, 1]` in the third training pair.
- **Columns.** `columns` gives each row, from the top edge down to the point,
  its place on that trip, which starts over as often as the rows need.
- **Box.** Place, size, and volume all follow from that list. The rules
  therefore hold for a point in every place: the worker tried all 1,296 places
  of the grids of up to 8 by 8 cells.
- **No validation rule.** A point gets its line wherever it lies.
- **No quote.** The kinds are bare words, the class has no default, and nothing
  throws a message.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Of 42,336 ways for the point to climb, eight give all three training outputs,
all with the same line. They differ in what no pair shows:

- **First direction.** At the left edge, a start to the left turns at once. The
  rules start to the right, the way the line visibly goes.
- **Height.** The line could reach the top edge or be ten rows long. The rules
  take the top edge, which the grid shows.
- **Color.** The line could have the point's color or always color 1. The rules
  take the point's.

The test pair, read after the rules were fixed, separates none of these.

### What the worker compared

| Formulation | Why not taken |
| --- | --- |
| A round trip, a column for each row, then the box | taken |
| `else` for the last case | a point described without its volume would pass and draw nothing |
| `x is 0` and `width is canvas_width` | right for 250 of the 1,296 places, only where the line reaches both sides |
| Always from the corner of the grid | right for 120 of the 1,296 places |
| One arithmetic statement with an absolute value or a minimum | divides by zero on a grid with one column |
| The box and the volume alone | do not say where the line turns |

### What the rules refuse

The rules refuse nothing on purpose. The worker ran them on 282 descriptions of
the training points with one thing wrong. Three raise an error, 97 give the
right output, 111 draw nothing, and 71 draw something wrong. A single cell
leaves no other way to divide a grid into objects.

The worker also sent the 282 through the solver's workbench offline, as an
unseen input. It refuses 243 and lets 39 pass, all of them drawn right. One more
can pass: without the volume, the state lists no columns, and a drawing of the
single cell alone is submitted, wrong.

### Checks

The dataset uses no form that the [dataset grammar](../arc.ebnf) lacked, so the
grammar stays as it was. A throwaway recognizer derives all 1,043 programs of
the 75 datasets from it, and at least one of them needs each alternative,
optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, and every
pair's masks merge to its input and to its output without overlap. All 4 input
states and all 4 output states come out again, and so do the stored input and
output states of all 75 datasets, 760 of 760 each. A second script read the
three training pairs anew and came to the same transformation. No hint was
given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 71st puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `f25ffba3`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 29-Dec-2026 00:18 | 0 | 0, an exact match | 24.0s | 17 | 173,455 and 2,211 | $0.0034 |
| `further1` | 29-Dec-2026 00:18 | 0 | 0, an exact match | 54.6s | 20 | 248,379 and 2,172 | $0.0046 |
| `further2` | 29-Dec-2026 00:18 | 0 | 0, an exact match | 71.8s | 19, 1 refused | 270,555 and 2,845 | $0.0065 |
| `further3` | 29-Dec-2026 00:19 | 0 | 0, an exact match | 45.4s | 22, 1 refused | 333,166 and 2,452 | $0.0050 |
| `further4` | 29-Dec-2026 00:20 | 0 | 0, an exact match | 48.8s | 18 | 270,323 and 2,072 | $0.0033 |
| `further5` | 29-Dec-2026 00:20 | 0 | 0, an exact match | 63.3s | 18 | 250,581 and 2,030 | $0.0045 |
| `further6` | 29-Dec-2026 00:20 | 0 | 0, an exact match | 101.8s | 26, 3 refused | 439,588 and 3,768 | $0.0060 |
| `further7` | 29-Dec-2026 00:21 | 0 | 0, an exact match | 95.5s | 17 | 211,389 and 2,052 | $0.0051 |
| `further8` | 29-Dec-2026 00:22 | 0 | 0, an exact match | 97.7s | 19, 1 refused | 256,463 and 2,843 | $0.0056 |
| `further9` | 29-Dec-2026 00:23 | 0 | 0, an exact match | 85.5s | 21, 1 refused | 292,902 and 2,224 | $0.0043 |
| `further10` | 29-Dec-2026 00:24 | 0 | 0, an exact match | 48.5s | 18 | 250,795 and 2,096 | $0.0052 |

Each run was
`bun --no-env-file run agentic a3df8b1e --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `3e23d6fe` (`nucleoid 1.0.0`), and no dataset changed
during them. Another session pushed an empty commit, `ef868611`, meanwhile. The
solver offers its model every instruction dataset, this one with its annotated
test pair included, as the ARC instructions intend at this stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

In every run the agent read this dataset first and took over its rules
unchanged, apart from the name of the kind, which the solver renames in its
examples. All 11 drawings of the test object were right at the first try. The
workbench refused 7 of 215 calls.

Practice shows what is still weak. A practice copy lies in the second column of
a grid with 11 rows, so its line does not start at the edge. The rules gave
every copy the right list of columns. Even so, only 7 of 15 practice drawings
followed that list. Of the 8 wrong ones, 7 left out the copy's own cell. The
workbench rejected 5 of the 8 and validated 3, because their box and volume are
right.

## Open items

- **A drawing can ignore the list in its state and pass.** For a line that no
  training pair shows, the workbench compares only the box and the volume.
  Offline, the worker drew the training lines upside down, mirrored, or along
  the edge, and all 9 wrong drawings passed.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` compare a drawing with a list of its output state wherever the
    two agree in every training drawing of that kind. The list holds either the
    drawn places or the column of each row. Offline, with each training pair
    held out in turn, this applies to 60 objects of 8 datasets and raises no
    false alarm.
  - Among this round's practice drawings the check would refuse the 8 wrong ones
    and none of the 7 right ones. In the runs of
    [`99b1bc43`](ARC-NUC-99b1bc43.md) and [`ce4f8723`](ARC-NUC-ce4f8723.md) it
    would refuse 12 of 34 validated ones. Seven of these are wrong. Three are
    right, but their list is wrong, because the agent had described a figure
    with a wrong place. For two the rules give no whole row, so nothing decides
    them. The check would miss one wrong drawing that follows a wrong list.
  - This recount corrects the record of `ce4f8723`, which calls all 20 validated
    practice drawings right. All have the right shape, but 3 stand in the wrong
    place, and for 6 the rules give no whole row.
- **A left-out volume can end in a wrong answer**, as said above.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument, as the record of [`67e8384a`](ARC-NUC-67e8384a.md) proposes.
- **First direction, height, and color** stay open, as said above.
- **Quote-free spellings.** This dataset holds no quote. The 75 datasets hold 75
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
