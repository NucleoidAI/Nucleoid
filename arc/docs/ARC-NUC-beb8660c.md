# ARC-NUC-beb8660c -- Bars Piled by Length

Progress record for ARC training puzzle `beb8660c`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/beb8660c.json`](../data/training/beb8660c.json) |
| Instruction dataset | [`dataset.beb8660c.json`](../dataset/dataset.beb8660c.json): the puzzle's 3 original training pairs and its test pair, 22 instances, one per bar; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the count description `count … in` of [NUC 235](../../docs/nuc-0235.md), the counting quantifier `exactly 1 … in` of [NUC 176](../../docs/nuc-0176.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; three suggestions of earlier records come up again: report the cells that no typed matrix covers, let the agent name cells instead of typing a matrix, and name the wrong cells instead of the right numbers, as in the records of [`dc1df850`](ARC-NUC-dc1df850.md), [`cf98881b`](ARC-NUC-cf98881b.md), and [`a5f85a15`](ARC-NUC-a5f85a15.md) |
| Solver runs | 11 local runs of `agentic` on 31-Dec-2026 (UTC): the scored run and ten further runs, all exact matches |
| Updated | 31-Dec-2026 |

## Puzzle

Each training input shows bars on an empty ground. Every bar is one row high and
lies in a row and a color of its own. The output holds the same bars as a pile
in the lower right corner. The longest lies at the bottom, each shorter one on
the next longer one, and all of them end at the right edge.

The grids have 10 rows and 7 columns, 7 and 4, and 3 and 3, with 7, 4, and 3
bars. In each of them the lengths are the whole numbers from 1 to the number of
columns, each once. The longest bar, in color 8, already fills the lowest row.

`/arc-dataset` chose this puzzle by default, among the 292 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix, 70 cells, is the smallest among them, and no other puzzle
shares it. All its training matrices have 214 cells.

## Gestalt overview

- **Whole grid.** The input is a loose set of bars above a full one. The output
  is a staircase in the lower right corner.
- **Figures.** The bars, each a run of one color.
- **Relations.** Which bar is longer than which, and the right and the lower
  edge.
- **Change.** The bars are sorted by length into a pile without a gap. This is
  no fall, since a bar moves up in two of the three pairs. Lengths and colors
  stay.
- **World model.** One object per bar, the figure seen first. Nothing finer was
  needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and no others:

```nuc
$Object.kind is l8001 if [$Object.width, $Object.height].sort() is [1, $Object.volume] else unknown

if $Object.kind is not l8001 or not exactly 1 bar in Object: bar.volume is $Object.volume:
    throw 'Object {{$Object.id}} must be one whole bar with a length of its own'

if $Object.kind is l8001:
    $Object.x is canvas_width - $Object.width
    $Object.y is canvas_height - $Object.height - count bar in Object: bar.volume > $Object.volume
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l8001` is a line in either direction, one cell thick and without a
  gap. Every bar is one.
- **Check.** Each object must be one whole bar with a length of its own. Two
  bars of one length would get the same row, and the parts of a bar would count
  as bars.
- **Change.** A bar goes to the right and the lower edge, one row higher for
  every longer bar. So the longest gets the lowest row without a case of its
  own.
- **Quotes.** One, the message of the check. Its bare spelling is a
  `SyntaxError`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

The [dataset grammar](../arc.ebnf) already fits. All 1,683 programs of the 113
datasets derive from it, and each of its 125 narrowings refuses at least one of
them.

### What the training pairs leave open

Of 2,100 ways to order the bars, to place the pile, and to keep a bar where it
is, 90 give all three outputs. All 90 go by length, with the longest at the
bottom.

- **Rank or length.** The pairs do not show whether a bar's row comes from its
  rank among the bars or from its length alone, since no length is missing. The
  rules take the rank. With the length alone, a missing length would leave an
  empty row in the pile.
- **The longest bar.** A longest bar that lies higher up moves to the lower
  edge.
- **Equal lengths and thicker bars.** Refused.
- **An upright bar.** It stands on the lower edge in the last column, one row
  higher for every longer bar.

### What the worker compared

Fifteen other rule sets give the training outputs too. These are the closest:

| Rule set | Why not |
| --- | --- |
| Rank by a count of the longer bars | taken |
| A count that includes the bar itself | shorter, but 6 of the 14 practice copies hang below the lower edge |
| The row from the length alone | a missing length leaves a gap in the pile |
| The place in a sorted list | speaks of an index instead of a relation |
| The sum of the heights below | upright practice copies leave the grid at the top |
| Upright bars laid down first | three more statements for a turn that no pair shows |
| A check of the kind alone | 110 of 592 wrong divisions of the training grids give a wrong output |

### What the rules do with other input

The rules refuse all 592 divisions of the training grids into other objects than
the bars. Of 500 descriptions with one thing wrong they refuse 249, and 239
still give the right output, most of them with a wrong place or orientation,
which no rule reads. The solver notices the last 12 on any input.

The caller ran the rules on 120 random boards of its own. All 80 without two
equal lengths came out as a pile by rank, 30 of them with a gap in the lengths
that the length alone would show. All 40 with two equal lengths were refused.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff.

The training pairs are the puzzle's, and every pair's masks merge to its input
and to its output. All 22 input states and all 22 output states come out again,
and so do the stored input and output states of all 113 datasets, 1,220 of 1,220
each. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). On its 292 pages no text overlaps another or
leaves its frame. The puzzle joined the **ARC Benchmark** workflow's list, as
its 109th puzzle, and became the default in `arc/agentic/arc.config.json`, in
place of `3428a4f5`.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 31-Dec-2026 15:38 | 0 | 0, an exact match | 176.7s | 29 | 375,440 and 9,058 | $0.0067 |
| `further1` | 31-Dec-2026 15:42 | 0 | 0, an exact match | 166.7s | 34, 2 refused | 639,692 and 16,471 | $0.0110 |
| `further2` | 31-Dec-2026 15:41 | 0 | 0, an exact match | 139.0s | 31 | 449,479 and 9,191 | $0.0077 |
| `further3` | 31-Dec-2026 15:46 | 0 | 0, an exact match | 590.5s | 72, 10 refused | 1,472,289 and 65,047 | $0.0453 |
| `further4` | 31-Dec-2026 15:47 | 0 | 0, an exact match | 372.3s | 61, 11 refused | 1,215,815 and 40,954 | $0.0306 |
| `further5` | 31-Dec-2026 15:54 | 0 | 0, an exact match | 312.2s | 48, 8 refused | 917,797 and 34,397 | $0.0365 |
| `further6` | 31-Dec-2026 15:56 | 0 | 0, an exact match | 361.4s | 29 | 373,062 and 9,085 | $0.0158 |
| `further7` | 31-Dec-2026 15:59 | 0 | 0, an exact match | 170.7s | 38 | 432,041 and 9,354 | $0.0133 |
| `further8` | 31-Dec-2026 16:03 | 0 | 0, an exact match | 180.9s | 33, 2 refused | 514,524 and 14,671 | $0.0161 |
| `further9` | 31-Dec-2026 16:06 | 0 | 0, an exact match | 353.0s | 54, 6 refused | 912,008 and 31,663 | $0.0359 |
| `further10` | 31-Dec-2026 16:08 | 0 | 0, an exact match | 170.7s | 33, 1 refused | 571,040 and 11,350 | $0.0197 |

Each run was
`bun --no-env-file run agentic beb8660c --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `5667b05e` (`nucleoid 1.0.0`, built at `7afbd175`, since
when `src/` has not changed), and no dataset changed during them. The solver
offers its model every instruction dataset, this one with its annotated test
pair included, as the ARC instructions intend at this stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**All eleven runs are exact matches.** In each of them, all eight drawings for
the test input and all seven practice drawings were right.

**All runs ended with the dataset's rules**, in four of them with small
differences. `further6` chose other words for the kind and for the counted bars.
`further3` and `further9` moved the error message up to the line of its
condition. `further1` wrote each rule on one line. Nucleoid then takes only the
first assignment as the body of the condition, so the second one holds for every
object. Here every object is a bar, which makes no difference.

**Most refused calls had a bar in the wrong place of a typed matrix.**
The solver refused 40 of 462 calls. 29 of them, in four runs, describe the test
input. In 28 of these, one bar, or in `further9` seven, stood in the wrong row
of its matrix, and twice a bar was one cell too long. The numbers in the
descriptions were right for all 66 bars that this counts. The refusal named only
the misplaced cells, and 23 times the agent sent exactly the same call again.
`further3`, `further4`, `further5`, and `further9` went round in circles this
way, and the solver started each of them over in a new session. There the first
or second try was right.

**`further3` was started over twice.** The second time it had typed a bar of
training pair 1 one cell too short. Its numbers were right, but the refusal gave
the length of the typed bar as the expected one. The agent changed the right
numbers to fit the wrong cells. The solver took that, with two checks left open,
and got the same description five more times.

The four runs cost $0.1483 of the $0.2386 for all eleven.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **Typed matrices.** Two changes in
  `arc/agentic/src/workbench/tools/modeling.ts`, suggested, not applied:
  - As in the record of [`dc1df850`](ARC-NUC-dc1df850.md): when a matrix holds a
    misplaced cell, also report the cells that no matrix covers. In 28 of the 29
    cases here these show the right places of the misplaced bars, and in the
    last one no cell is uncovered.
  - As in the record of [`cf98881b`](ARC-NUC-cf98881b.md): let the agent name an
    object's cells by its colors and box instead of typing a matrix. Here the
    box was right for all 66 bars.
- **A refusal that names the right numbers instead of the wrong cells.**
  Suggested, not applied, as in the record of [`a5f85a15`](ARC-NUC-a5f85a15.md):
  in `misdescribed` of `arc/agentic/src/workbench/findings.ts`, name the cells
  of the matrix when the numbers are right. That record takes the matrix's cells
  inside the described box to tell. `further3` shows that the grid's own cells
  there are the better test, since a matrix can also lack one of them.
  - In the 517 runs of this command so far, this test finds right numbers for
    132 of the 182 objects that were refused for their numbers. In 6 of them the
    matrix lacks a cell.
  - After these 132 refusals the agent changed the numbers 62 times and
    corrected the matrix 28 times.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** The 113 datasets hold 104 quotes, one of them in
  this dataset, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
