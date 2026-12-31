# ARC-NUC-67a423a3 -- Ring Around a Crossing

Progress record for ARC training puzzle `67a423a3`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/67a423a3.json`](../data/training/67a423a3.json) |
| Instruction dataset | [`dataset.67a423a3.json`](../dataset/dataset.67a423a3.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one cross for each grid, whose crossing gets a ring of color 4; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the plural description of [NUC 228](../../docs/nuc-0228.md), the count description of [NUC 235](../../docs/nuc-0235.md), the integer ranges of [NUC 148](../../docs/nuc-0148.md), the membership tests of [NUC 97](../../docs/nuc-0097.md), the noun query `max of` of [NUC 75](../../docs/nuc-0075.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; suggested is a comparison of a drawing's colors with what the training drawings show, as in the record of [`a87f7484`](ARC-NUC-a87f7484.md) |
| Solver runs | 11 local runs of `agentic` on 31-Dec-2026 (UTC): the scored run did not pass and differs by 8; of ten further runs nine are exact matches, and `further3` differs by 4 |
| Updated | 31-Dec-2026 |

## Puzzle

Each training input is a square grid of 4, 8, or 6 rows. One full row in one
color and one full column in another cross, and the row lies on top in the first
pair, the column in the other two. In the output the eight cells around the
crossing have color 4, those of the two lines as well as the empty ones. The
crossing itself and all other cells stay as they are.

`/arc-dataset` chose this puzzle by default, among the 299 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Several of
them share the smallest largest training matrix, 64 cells. Of these, this puzzle
has the fewest training cells in all, 232.

## Gestalt overview

- **Whole grid.** One large cross in two colors, from edge to edge. The output
  is the same picture with a small square ring around the crossing.
- **Figures.** The cross is seen first, then its two lines.
- **Relations.** The lines share one cell. Which of them lies on top makes no
  difference.
- **Change.** It happens at one place, around the crossing. The ring takes four
  cells of the lines and four of the ground.
- **World model.** One object for each grid, the whole cross, the figure seen
  first. Nothing finer was needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and `crossing`, the column and the row of
the shared cell:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, crossing: list):

$Object.kind is l1707 if $Object.volume@first is $Object.width + $Object.height - 1 else unknown

if $Object.kind is not l1707 or $Object.crossing[0] not in $Object.x..<$Object.x + $Object.width or $Object.crossing[1] not in $Object.y..<$Object.y + $Object.height:
    throw 'Object {{$Object.id}} must be a row and a column that share its crossing'

if $Object.kind is l1707:
    $Object.rim is (those row in 0..<canvas_height, column in 0..<canvas_width: max of [Math.abs(column - $Object.crossing[0]), Math.abs(row - $Object.crossing[1])] is 1).map(cell => [cell.column, cell.row])
    $Object.rim_color is 4
    $Object.volume is $Object.volume@first + (count cell in $Object.rim: cell[0] is not $Object.crossing[0] and cell[1] is not $Object.crossing[1])
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l1707` is a cross of one row and one column: together they have one
  cell less than its width and its height.
- **Validation.** The object must be such a cross, and its crossing must lie
  inside its box, because the ring is laid around that place. The box, the
  volume, and the orientation do not tell where the lines cross.
- **Rim.** The list names all cells of the grid that are one step away from the
  crossing, and `rim_color` is their new color. Every other cell keeps its own,
  so no rule needs the colors of the lines.
- **Volume.** It grows by the cells of the ring that lie on neither line.
- **Quotes.** One, the message of the check. Its bare spelling parses, but an
  object that the rule refuses then throws `class Object` instead of the
  message. The same holds for the messages of `cf98881b`, `a5f85a15`, and
  `dc1df850`, whose records name an error here by mistake.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

The ring itself is settled. The worker tried 279,279 readings: 13 ways to name
its middle, 1,023 sets of cells around it, 7 colors, and 3 ways to choose among
empty and colored cells. Seven give all three outputs, and all of them recolor
the same eight cells with color 4. The pairs do not show:

- **What names the middle.** In every training grid the crossing lies on the
  main diagonal. The rules take the cell that the two lines share.
- **A crossing at the edge of the grid.** The rules cut the ring off there.
- **Lines that end before the edge, or two lines of one color.** The rules draw
  the ring all the same.
- **Several crossings, or a line two cells wide.** The rules refuse them.

### What the worker compared

All of these give the three training outputs.

| Rule set | Why not |
| --- | --- |
| One cross, with the ring as a list | taken |
| The same without the list | the state no longer says which cells turn 4 |
| The same without the check | 432 of the 550 divisions below then give a wrong picture |
| An arm required on every side of the crossing | refuses each crossing at the edge of a grid, which no pair rules out |
| Two lines, each with the ring | twice the statements, and two drawings that share cells; turned one by one in the practice copies, the lines no longer cross |
| Two lines and the crossing as a third object | the practice copies fall apart in the same way |

What the first one costs: the solver cannot measure `crossing`.

### What the rules do with other input

The worker divided the training grids into other objects in 550 ways. The rules
refuse 547 and give the right output for the other three, the whole crosses. Of
411 descriptions with one thing wrong they refuse 234, and 72 still give the
right output. The solver notices 61 of the other 105 on any input and 18 more on
a training input, but not 26 with a wrong `crossing`.

The caller ran the rules on 100 random crosses of its own, most of the grids not
square, 74 with the crossing at an edge or in a corner. All 100 output states
are right.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff.

The training pairs are the puzzle's, and every pair's masks merge to its input
and to its output. All 4 input states and all 4 output states come out again,
and so do the stored input and output states of all 106 datasets, 1,098 of 1,098
each. No hint was given.

[NUC 278](../../docs/nuc-0278.md) was accepted while the worker wrote the
dataset. The caller then built the runtime again and repeated all checks with it
before the scored run.

The [dataset grammar](../arc.ebnf) did not change. All 1,521 programs of the 106
datasets derive from it, and each of its 118 narrowings refuses at least one of
them.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). On its 265 pages no text overlaps another or
leaves its frame. The puzzle joined the **ARC Benchmark** workflow's list, as
its 102nd puzzle, and became the default in `arc/agentic/arc.config.json`, in
place of `dc1df850`.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 31-Dec-2026 03:41 | 8 | 8 | 119.6s | 26, 3 refused | 463,373 and 3,949 | $0.0117 |
| `further1` | 31-Dec-2026 03:44 | 0 | 0, an exact match | 108.1s | 19, 1 refused | 284,155 and 3,831 | $0.0084 |
| `further2` | 31-Dec-2026 03:43 | 0 | 0, an exact match | 95.8s | 25 | 502,088 and 4,325 | $0.0114 |
| `further3` | 31-Dec-2026 03:45 | 4 | 4 | 129.8s | 23, 1 refused | 374,784 and 6,013 | $0.0117 |
| `further4` | 31-Dec-2026 03:46 | 0 | 0, an exact match | 109.9s | 26, 2 refused | 527,845 and 3,927 | $0.0125 |
| `further5` | 31-Dec-2026 03:47 | 0 | 0, an exact match | 112.8s | 26, 2 refused | 503,583 and 3,625 | $0.0117 |
| `further6` | 31-Dec-2026 03:48 | 0 | 0, an exact match | 130.6s | 26, 3 refused | 502,219 and 3,801 | $0.0133 |
| `further7` | 31-Dec-2026 03:52 | 0 | 0, an exact match | 138.3s | 24, 1 refused | 451,244 and 3,964 | $0.0107 |
| `further8` | 31-Dec-2026 03:56 | 0 | 0, an exact match | 128.7s | 26, 2 refused | 514,540 and 3,626 | $0.0097 |
| `further9` | 31-Dec-2026 03:57 | 0 | 0, an exact match | 112.7s | 24 | 455,930 and 3,644 | $0.0125 |
| `further10` | 31-Dec-2026 03:59 | 0 | 0, an exact match | 94.6s | 25, 2 refused | 479,388 and 4,005 | $0.0121 |

Each run was
`bun --no-env-file run agentic 67a423a3 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `375cfbc5` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**The scored run did not pass.** It differs by 8. Nine of the ten further runs
are exact matches. All runs took over the dataset's rules unchanged, apart from
the names of the kinds, which the solver changes in its examples.

**`run` and `further3` drew something else than their states say.** In all
eleven runs the description and the output state of the test input are right,
the list of the ring's cells included. But `run` drew the ring one column too
far to the right, and `further3` left the four cells of the ring that lie on the
lines in the colors of their lines. Both drawings have the right box and volume,
and the workbench compares nothing else.

**Practice was hard, and most runs did without it.** Of 31 practice drawings the
workbench refused 29, and nine runs went on to the test input without a single
accepted one. Eight of these nine are exact matches.

- In 22 of the 31 copies the agent stated a wrong `crossing`. 15 times it moved
  the place by a column and a row, as the copy is, but did not turn it. Nothing
  notices that, since the solver does not measure the place.
- One of the two accepted drawings shows the same mistake that `further3` later
  made on the test input. The workbench had let it pass.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **A drawing with wrong colors can pass.** This is what the scored run failed
  on.
  - Suggested, not applied, as in the record of
    [`a87f7484`](ARC-NUC-a87f7484.md): in
    `arc/agentic/src/workbench/findings.ts`, let `misdrawn` compare the colors
    of a drawing with what all training drawings of its kind share. Here they
    show that the cells in `rim` have `rim_color` and that every other cell of
    the cross keeps its color.
  - The check refuses both wrong test drawings of this puzzle and none of the
    nine right ones. In the caller's 440 runs of 40 puzzles, 28 submitted a
    wrong test drawing. The check alone refuses 12 of them, and none of the 533
    right ones that it and the other suggested checks can judge.
  - No run shows yet whether the agent then draws the figure right.
- **A wrong `crossing` in a practice copy** goes unnoticed. The simple test
  whether the place is a cell of the cross would notice only 2 of the 22.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** The 106 datasets hold 97 quotes, one of them in this
  dataset, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
