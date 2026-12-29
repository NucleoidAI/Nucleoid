# ARC-NUC-e179c5f4 -- Bouncing Line on a Colored Ground

Progress record for ARC training puzzle `e179c5f4`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/e179c5f4.json`](../data/training/e179c5f4.json) |
| Instruction dataset | [`dataset.e179c5f4.json`](../dataset/dataset.e179c5f4.json): the puzzle's 3 original training pairs and its test pair, 4 point instances, one per pair; one rule decides the object's kind from its volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the integer ranges of [NUC 148](../../docs/nuc-0148.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; two are suggested, not applied: hold a drawing to its object's own cells where every training drawing keeps them, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 11 local runs of `agentic` on 29-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 29-Dec-2026 |

## Puzzle

The training inputs are those of [`a3df8b1e`](ARC-NUC-a3df8b1e.md): an empty
grid of 10 rows and 2, 3, or 4 columns with a single cell of color 1 in its
lower left corner. The same line climbs from that cell to the top edge, one
column across per row, and turns back at each side edge. Here, though, no cell
of an output stays empty. Every cell that the line leaves takes color 8.

`/arc-dataset` chose this puzzle by default, among the 329 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 40, and it has the fewest cells in total
among the available puzzles with that count, 180.

## Gestalt overview

- **Whole grid.** An empty, tall grid with one cell in its corner becomes a
  completely filled grid: one zigzag from bottom to top on an even ground.
- **Figures.** The point in the input. The line and the ground in the output.
- **Relations.** The point is the lower end of the line and has its color. The
  line turns at both side edges and ends at the top edge. The ground is every
  cell that the line leaves.
- **Change.** The point becomes the whole picture.
- **World model.** One object per grid, the point that becomes the picture, so
  nothing finer is needed. Its box, volume, and ground color do not say where
  the line runs, so one rule also lists the line's columns.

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
    $Object.ground_color is 8
    $Object.x is 0
    $Object.y is 0
    $Object.width is canvas_width
    $Object.height is canvas_height
    $Object.volume is $Object.width * $Object.height

if $Object.kind is unknown:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** An object of one cell is `l7544`, a single point. Any other is
  `unknown` and leaves no cell.
- **Line.** `round_trip` and `columns` are the statements of
  [`a3df8b1e`](ARC-NUC-a3df8b1e.md), word for word.
- **Ground.** `ground_color` is the color of every cell that `columns` does not
  name. It has a name of its own, because `fill_color` in the other datasets is
  the color of every cell that an object draws.
- **Box.** The picture fills the grid, wherever the point lies.
- **No validation rule.** Each point gets its picture on its own.
- **No quote.** The kinds are bare words, the class has no default, and nothing
  throws a message.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Of 508,032 ways to combine a line with a ground, 24 give all three training
outputs, all with the same cells. They are the eight lines that `a3df8b1e`
leaves open, each with one of three grounds: the whole grid, the rows that the
line crosses, or the line's box. The rules fill the grid, because no output has
an empty cell. No pair shows a point of another color or above the last row, so
the ground could also depend on either.

### Which object owns the ground

The worker tried each owner at the solver's workbench, offline:

| Owner of the ground | Result |
| --- | --- |
| The point, which becomes the whole picture | taken: submitted, right |
| An object of its own without a cell in the input | refused with `empty_instance` |
| An object that a rule creates | refused with `unknown_object` |
| None, as in `a3df8b1e` | submitted, wrong |

### What the worker compared

| Formulation | Why not taken |
| --- | --- |
| A round trip, a column for each row, the ground, then the box | taken |
| `else` for the last case | a point described without its volume would pass and draw nothing |
| The line's columns in one statement that repeats the trip | one statement shorter, but it no longer names the way across and back |
| The line's columns in one statement of arithmetic | fails on a grid with one column |
| No `x is 0` | right only for a point in the first column |

### What the rules refuse

The rules refuse nothing on purpose. The worker ran them on 288 descriptions of
the training points with one thing wrong. Three raise an error, 103 give the
right output, 111 draw nothing, and 71 draw something wrong. A single cell
leaves no other way to divide a grid into objects.

The worker also sent the 288 through the solver's workbench offline, as an
unseen input. It refuses 243 and lets 45 pass, all of them drawn right. Six
leave out `x` or the volume. Their state names no line or no kind, so the
drawing is a guess, and a wrong guess can pass.

### Checks

The dataset uses no form that the [dataset grammar](../arc.ebnf) lacked, so the
grammar stays as it was. A throwaway recognizer derives all 1,051 programs of
the 76 datasets from it, and at least one of them needs each alternative,
optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, and every
pair's masks merge to its input and to its output without overlap. All 4 input
states and all 4 output states come out again, and so do the stored input and
output states of all 76 datasets, 764 of 764 each. A second script read the
three training pairs anew and came to the same transformation. No hint was
given.

Two things that the worker saw before it fixed the rules are on record here:

- **The test input and its line.** The dataset of `a3df8b1e`, which it read as a
  reference, holds the same test input and the same line without the ground. No
  choice depends on that, since all 24 readings give the same test output.
- **A run's result.** The message of the commit for `a3df8b1e` states how that
  puzzle's runs ended. No rule follows from it. Later workers are told to read
  no commit body.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 72nd puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `a3df8b1e`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 29-Dec-2026 01:06 | 0 | 0, an exact match | 155.8s | 17, 1 refused | 202,901 and 3,288 | $0.0039 |
| `further1` | 29-Dec-2026 01:09 | 0 | 0, an exact match | 108.3s | 18 | 229,320 and 2,079 | $0.0051 |
| `further2` | 29-Dec-2026 01:09 | 0 | 0, an exact match | 102.6s | 17 | 201,977 and 2,038 | $0.0049 |
| `further3` | 29-Dec-2026 01:11 | 0 | 0, an exact match | 146.8s | 18 | 256,050 and 2,059 | $0.0043 |
| `further4` | 29-Dec-2026 01:11 | 0 | 0, an exact match | 139.0s | 18 | 235,228 and 2,080 | $0.0033 |
| `further5` | 29-Dec-2026 01:13 | 0 | 0, an exact match | 120.6s | 16 | 196,970 and 2,364 | $0.0027 |
| `further6` | 29-Dec-2026 01:13 | 0 | 0, an exact match | 125.1s | 18 | 256,050 and 2,059 | $0.0040 |
| `further7` | 29-Dec-2026 01:15 | 0 | 0, an exact match | 114.9s | 18 | 256,237 and 2,081 | $0.0032 |
| `further8` | 29-Dec-2026 01:15 | 0 | 0, an exact match | 112.0s | 18 | 235,189 and 2,080 | $0.0036 |
| `further9` | 29-Dec-2026 01:17 | 0 | 0, an exact match | 103.1s | 18, 1 refused | 241,084 and 2,702 | $0.0032 |
| `further10` | 29-Dec-2026 01:17 | 0 | 0, an exact match | 101.3s | 18 | 256,134 and 2,059 | $0.0035 |

Each run was
`bun --no-env-file run agentic e179c5f4 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `4bc144a7` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

In every run the agent read this dataset first and that of `a3df8b1e` second.
It confused them in none: all eleven took over this dataset's rules unchanged,
apart from the name of the kind, which the solver renames in its examples. All
11 drawings of the test object were right at the first try. The workbench
refused 2 of 194 calls.

All 11 practice drawings were right too, against 7 of 15 for `a3df8b1e`, whose
copies have the same lines without a ground. These runs do not show why.

## Open items

- **A drawing with a wrong line can pass.** For a picture that no training pair
  shows, the workbench compares only the box and the volume. Offline, the worker
  drew each training picture upside down, mirrored, without its line, and with
  the two colors swapped, and all 12 passed.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` report a drawing that changes its object's own cells, where every
    training drawing of that kind keeps them, as the record of
    [`f25ffba3`](ARC-NUC-f25ffba3.md) proposes. It would refuse all 12. Offline,
    with each training pair held out in turn, it now applies to 141 objects of
    28 datasets and raises no false alarm. It would not notice a line that
    starts right and turns wrongly later.
- **A left-out number can end in a wrong answer**, as said above.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument, as the record of [`67e8384a`](ARC-NUC-67e8384a.md) proposes.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** This dataset holds no quote. The 76 datasets hold 75
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
