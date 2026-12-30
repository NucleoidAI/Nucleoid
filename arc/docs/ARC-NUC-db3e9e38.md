# ARC-NUC-db3e9e38 -- Striped Triangle from a Hanging Line

Progress record for ARC training puzzle `db3e9e38`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/db3e9e38.json`](../data/training/db3e9e38.json) |
| Instruction dataset | [`dataset.db3e9e38.json`](../dataset/dataset.db3e9e38.json): the puzzle's 2 original training pairs and its test pair, 3 line instances, one per pair; each line gains shorter and shorter columns on both sides, in two colors in turn; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the integer range of [NUC 148](../../docs/nuc-0148.md), the counting quantifier of [NUC 176](../../docs/nuc-0176.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two suggestions that earlier records make as well, a practice copy that is not turned and no credit for a copy with nothing to draw |
| Solver runs | 11 local runs of `agentic` on 30-Dec-2026 (UTC), the scored run and ten further runs: all exact matches |
| Updated | 30-Dec-2026 |

## Puzzle

Each training input is a grid with one upright line of color 7 that hangs from
the top edge. In the output the line stays, and further columns hang from the
same edge on both sides of it. Each is one cell shorter than its neighbor nearer
the line, and they take color 8 and color 7 in turn, until no cell is left or
the grid ends.

`/arc-dataset` chose this puzzle by default, among the 307 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 56, and its training matrices have 182
cells in all.

## Gestalt overview

- **Whole grid.** An input is an empty grid with one line hanging from the top.
  The output shows a striped triangle there, with its tip at the bottom.
- **Figures.** One in the input, the line, and one in the output, the triangle,
  whose axis is that line.
- **Relations.** Each column starts in the same row as its neighbor nearer the
  line, is one cell shorter, and has the other of the two colors. The sides of
  the grid cut the figure off.
- **Change.** The line repeats itself outward to both sides, one cell shorter
  each time. The line itself stays.
- **World model.** One object, the whole line. This big-picture model was the
  start, and it was enough. The output state lists the columns of the figure.

## Dataset

The dataset holds the two original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and the line's `color`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l8001 if $Object.width@first is 1 and $Object.volume@first is $Object.height else unknown

if not exactly 1 line in Object: line.x@first is $Object.x@first:
    throw 'Object {{$Object.id}} must hold every cell of its column'

if $Object.kind is l8001:
    $Object.columns is (0..<canvas_width).map(x => ({x: x, height: $Object.height - Math.abs(x - $Object.x@first), color: $Object.color if (x - $Object.x@first) % 2 is 0 else 8})).filter(column => column.height > 0)
    $Object.x is $Object.columns.min(column => column.x)
    $Object.width is $Object.columns.length
    $Object.volume is $Object.columns.sum(column => column.height)

if $Object.kind is unknown:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l8001` is a vertical line, as in
  [`dataset.bdad9b1f.json`](../dataset/dataset.bdad9b1f.json): one column with
  no gap in it.
- **Columns.** One statement holds the whole transformation. A column's distance
  from the line says how much shorter it is and which of the two colors it has.
  The box and the volume follow from the list. They could not replace it: 7,147
  figures of seven columns share those of the second output.
- **Validation.** Each object must have its column for itself. A part of the
  line would grow into a figure of its own.
- **Quotes.** One, the message of the validation rule. Its bare spelling is a
  `SyntaxError`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Of 27,648 ways to set columns beside the line, 8 give both outputs. They are one
figure and differ only in what no pair shows:

- **Where the columns begin.** At the line's own upper end, as the rules say, or
  at the top edge of the grid.
- **The line's color.** It takes turns with 8, whatever it is. It could also be
  a fixed 7.
- **The 8.** The rules take it as fixed. It could also be the color after the
  line's.

Further points are open too:

- **How far the figure goes.** The rules set no limit. A limit of four columns
  on each side would fit both training pairs as well.
- **Other lines.** Lines in different columns each get their figure. A line that
  lies on its side is not drawn, because no pair shows at which end its columns
  would begin.

### What the worker compared

All of these give both training outputs.

| Formulation | Result |
| --- | --- |
| One list of columns, with the validation rule | taken |
| The same without the validation rule | 59 of the 67 ways to divide the training lines into objects give a wrong output; with it, none does |
| The validation rule asks for the only object on its canvas | also refuses two lines in different columns |
| Both colors written out, no `color` in the class | two constants instead of one, and a line of another color would turn 7 |
| Two lists, of heights and of colors | one statement more, and a reader has to match them |
| A kind only for lines at the top edge | one condition more that no pair asks for |

### What the rules do with other input

Of 549 descriptions of the training lines with something wrong, the rules refuse
11, and 50 still give the right output. The solver would notice the other 488 by
measuring the objects or comparing the outputs. Of the 67 ways to divide the
training lines into objects, the rules refuse all but the two whole lines. They
draw 800 of 800 random upright lines as the worker's own reading does.

The solver's practice copies turn the line on its side. The rules then draw
nothing.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff. All orders of the rules and the object
give the same states, 96 of 96 on the training pairs.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 3 input states and all 3 output states come out again, and so do the
stored input and output states of all 98 datasets, 993 of 993 each. No hint was
given.

The [dataset grammar](../arc.ebnf) already fits. All 1,369 programs of the 98
datasets derive from it, and each of its 112 narrowings refuses at least one of
them.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 94th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `29c11459`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 30-Dec-2026 16:08 | 0 | 0, an exact match | 89.7s | 15 | 213,295 and 2,557 | $0.0028 |
| `further1` | 30-Dec-2026 16:09 | 0 | 0, an exact match | 47.0s | 17 | 277,290 and 2,124 | $0.0032 |
| `further2` | 30-Dec-2026 16:10 | 0 | 0, an exact match | 35.1s | 17 | 255,094 and 2,141 | $0.0030 |
| `further3` | 30-Dec-2026 16:10 | 0 | 0, an exact match | 52.5s | 16 | 249,421 and 2,101 | $0.0029 |
| `further4` | 30-Dec-2026 16:11 | 0 | 0, an exact match | 56.6s | 17 | 277,485 and 2,142 | $0.0032 |
| `further5` | 30-Dec-2026 16:12 | 0 | 0, an exact match | 44.3s | 18 | 241,459 and 2,185 | $0.0030 |
| `further6` | 30-Dec-2026 16:12 | 0 | 0, an exact match | 36.5s | 16 | 225,831 and 2,876 | $0.0030 |
| `further7` | 30-Dec-2026 16:13 | 0 | 0, an exact match | 47.8s | 17 | 277,485 and 2,142 | $0.0033 |
| `further8` | 30-Dec-2026 16:13 | 0 | 0, an exact match | 57.2s | 15 | 214,983 and 2,935 | $0.0030 |
| `further9` | 30-Dec-2026 16:14 | 0 | 0, an exact match | 53.9s | 17 | 277,485 and 2,142 | $0.0032 |
| `further10` | 30-Dec-2026 16:15 | 0 | 0, an exact match | 52.8s | 17 | 277,485 and 2,142 | $0.0030 |

Each run was
`bun --no-env-file run agentic db3e9e38 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `96df5862` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**All eleven runs drew the test output right.** All took over this dataset's
rules unchanged on the first try, apart from the name of the kind, which the
solver changes in its examples. The workbench refused none of 182 calls.

**Practice had nothing to draw in any run.** The copies turn the line on its
side, and the rules leave such a line out. The first copy opened the test input
all the same. In ten runs the agent made the second pair's copy as well and then
left it.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **The solver's practice does not reach the rules of this puzzle.** A wrong
  rule for upright lines would have opened the test input as well. In 74 of the
  352 runs of this command so far that reached the model, a practice pair
  counted although nothing was drawn for it.
  - Suggested, not applied, as in the record of
    [`496994bd`](ARC-NUC-496994bd.md): in `arc/agentic/arc.config.json`, add a
    copy that is moved but not turned to `workbench.synthesis.routines`. Offline
    both training lines then get their figures, of 15 and 24 cells.
  - Suggested, not applied, as in the record of
    [`bd4472b8`](ARC-NUC-bd4472b8.md): in
    `arc/agentic/src/workbench/progress.ts`, let a practice pair count only when
    at least one of its copies has something to draw.
  - Whether either would raise the score is not measured. So far runs without an
    accepted practice drawing do as well as the others: 111 of 114 are exact
    matches, against 218 of 238. The puzzles differ in both, so this shows no
    cause.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** The dataset's one quote waits for them. The 98
  datasets hold 91 in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
