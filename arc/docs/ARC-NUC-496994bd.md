# ARC-NUC-496994bd -- Mirror the Stack of Bars Downward

Progress record for ARC training puzzle `496994bd`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/496994bd.json`](../data/training/496994bd.json) |
| Instruction dataset | [`dataset.496994bd.json`](../dataset/dataset.496994bd.json): the puzzle's 2 original training pairs and its test pair, 3 stack instances, one per pair; the rules mirror the stack across the middle of the grid; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); the dataset holds no quote, and no quote-free NUC was started for the others, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes their bare spellings |
| Solver changes | None applied; a second practice copy for each pair, and practice pairs that count only with something to draw, are suggested, not applied |
| Solver runs | 11 local runs of `agentic` on 30-Dec-2026 (UTC): the scored run and ten further runs, all exact matches |
| Updated | 30-Dec-2026 |

## Puzzle

Each training input is a grid of 10 rows with a stack of horizontal bars at its
upper edge. Each bar has one color and is as wide as the grid. The rest is
empty. In the output the stack stays, and its mirror image lies at the lower
edge. So the grid reads the same from the bottom up as from the top down.

`/arc-dataset` chose this puzzle by default, among the 312 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 50, like that of one other, and of the two
its training matrices have the fewest cells in all, 160.

## Gestalt overview

- **Whole grid.** An input is a tall grid with a colored block at its upper edge
  and nothing below. An output has the block at both ends, with an empty band
  between them.
- **Figures.** The block, a stack of horizontal bars. An output shows two of
  them.
- **Relations.** The bars lie on one another without a gap, and the stack
  touches the upper edge. In the output the two stacks face each other across
  the middle of the grid.
- **Change.** The upper half is mirrored into the lower one. Nothing moves or
  turns, and no color changes.
- **World model.** One object per grid, the whole stack, which is the figure
  seen first. This big-picture model was the start, and it was enough. Bars,
  rows, and single cells would give the same output under the same rules.

## Dataset

The dataset holds the two original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and nothing else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if $Object.y + $Object.height@first <= canvas_height / 2 else unknown

if $Object.kind is l9100:
    $Object.mirror_direction is down
    $Object.height is canvas_height - 2 * $Object.y
    $Object.orientation is 0
    $Object.volume is 2 * $Object.volume@first

if $Object.kind is unknown:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object. They are those of
[`dataset.f25ffba3.json`](../dataset/dataset.f25ffba3.json), where a picture in
the lower half is mirrored upward, with the halves of the grid traded.

- **Kind.** `l9100` is an object that ends above the middle of the grid. Its
  mirror image then begins below the middle, and the two share no cell.
- **Change.** The stack and its mirror image become one figure. It leaves as
  many rows free below as above, and has twice the cells. `mirror_direction`
  says what is added. The colors are the stack's own, so the state names none.
- **Anything else.** An object that reaches past the middle stays `unknown`. It
  has no volume and is not drawn, because its mirror image could name a second
  color for a cell.
- **Validation.** The dataset has no validation rule. The kind already asks for
  the only assumption that the rules need.
- **Quotes.** None.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

The worker laid one more copy of the stack on each input, in all eight turns and
mirror images, at every place where it fits. That makes 196 pictures. Only the
mirror image and the half turn give an output, and only at the lower edge.

These points stay open:

- **Mirror image or half turn.** Every row reads the same from both sides, so
  both give the same picture. The rules take the mirror image, which keeps each
  cell in its column.
- **The mirror line.** For a stack that begins further down, it could be the
  middle of the grid, or the mirror image could always lie at the lower edge.
  The rules take the middle.
- **A stack higher than half of the grid.** No pair has one. The rules leave it
  out of the drawing.

### What the worker compared

| Formulation | Result |
| --- | --- |
| The stack mirrored across the middle of the grid | taken |
| The mirror image always at the lower edge | right for both pairs, but wrong for 391 of 518 other divisions of the stacks |
| The kind of an object in the first row | right for both pairs, but it draws neither practice copy |
| The kind of an object that begins in the upper half | right for both pairs and draws both practice copies, but for 291 of 521 random objects it gives some cells two colors |
| No word for the mirroring | the same numbers as for a plain second copy, so the state no longer says what to draw |
| No statement of the orientation | a stack of one bar is a line and would keep its angle, which is wrong for 51 of 150 random stacks |

### What the rules do with other input

The worker tried 518 other divisions of the training stacks into objects. All
give the right output, because the middle of the grid mirrors every part to its
place.

Each of 286 descriptions has one thing wrong. 191 of them still give the right
output. The other 95 draw nothing or something wrong, or leave out a place. The
solver would notice 93 of these when it measures the objects. The last two leave
out the height, and nothing notices them.

The solver's practice copies turn a stack by a quarter and move it by a cell. In
the first pair the stack is 3 rows high, and so is its copy, which the rules
mirror. In the second the 5 columns become 5 rows, which reach past the middle.
That copy stays `unknown`, so there is nothing to draw.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff. All orders of the rules, their
statements, and the object give the same states, in 1,728 runs.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 3 input states and all 3 output states come out again, and so do the
stored input and output states of all 93 datasets, 968 of 968 each. No hint was
given.

The kind rule is the first in the datasets that compares with `<=`, so the round
added that operator to the [dataset grammar](../arc.ebnf). With it, all
1,324 programs of the 93 datasets derive from the grammar, and each of its 111
narrowings refuses at least one of them.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 89th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `ff28f65a`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 30-Dec-2026 11:06 | 0 | 0, an exact match | 102.0s | 21, 2 refused | 310,602 and 3,385 | $0.0056 |
| `further1` | 30-Dec-2026 11:11 | 0 | 0, an exact match | 132.9s | 19 | 256,824 and 2,008 | $0.0042 |
| `further2` | 30-Dec-2026 11:08 | 0 | 0, an exact match | 96.2s | 20, 1 refused | 296,088 and 2,084 | $0.0040 |
| `further3` | 30-Dec-2026 11:15 | 0 | 0, an exact match | 134.1s | 17 | 213,572 and 1,872 | $0.0035 |
| `further4` | 30-Dec-2026 11:22 | 0 | 0, an exact match | 153.8s | 19 | 256,699 and 1,999 | $0.0029 |
| `further5` | 30-Dec-2026 11:25 | 0 | 0, an exact match | 141.5s | 19 | 274,926 and 1,976 | $0.0028 |
| `further6` | 30-Dec-2026 11:28 | 0 | 0, an exact match | 97.8s | 19 | 275,313 and 2,000 | $0.0038 |
| `further7` | 30-Dec-2026 11:33 | 0 | 0, an exact match | 85.4s | 17 | 219,395 and 1,965 | $0.0028 |
| `further8` | 30-Dec-2026 11:37 | 0 | 0, an exact match | 93.4s | 20 | 306,441 and 3,301 | $0.0035 |
| `further9` | 30-Dec-2026 11:38 | 0 | 0, an exact match | 78.1s | 19 | 273,168 and 1,999 | $0.0048 |
| `further10` | 30-Dec-2026 11:40 | 0 | 0, an exact match | 72.3s | 20, 1 refused | 275,812 and 2,146 | $0.0038 |

Each run was
`bun --no-env-file run agentic 496994bd --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `06ac6db1` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**All eleven runs drew the test output right.** They took over this dataset's
rules unchanged, apart from the name of the kind, which the solver renames in
its examples.

**Ten of the eleven drew their practice copy wrongly.** The copy of the first
pair lies in rows 1 to 3 of 10, counted from 0, so its mirror image belongs in
rows 6 to 8. Eight runs drew only two rows of it, and one of these also reversed
the order of the colors. Two drew the whole stack again, but one row too low, at
the edge of the grid. All ten left three free rows between the two stacks
instead of two. The workbench noticed each of them by the volume or the height
and skipped the pair.

**The second pair then let them pass.** Its copy reaches past the middle, so
there is nothing to draw, and the workbench counts such a pair as passed. The
ten runs went on to the test without one accepted practice drawing.

The workbench refused 4 of 210 calls: two descriptions whose matrices had the
wrong size, one step out of order, and a second drawing of a skipped copy.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **Practice can end without an accepted drawing.** That happened in 10 runs
  here and in 82 of the 297 runs of this command so far that reached the model.
  In 60 of the 82 every pair had been tried, because each pair offers one copy
  and one attempt. In 18 a copy with nothing to draw counted, although another
  pair was left. Whether more practice would change a result is not measured.
  - Suggested, not applied: in `arc/agentic/arc.config.json`, add a second entry
    to `workbench.synthesis.routines`, such as a move without a turn. Each pair
    then offers a second copy. Here both stacks would stay in the upper half.
  - Suggested, not applied, as in the record of
    [`bd4472b8`](ARC-NUC-bd4472b8.md): in
    `arc/agentic/src/workbench/progress.ts`, let a practice pair count only when
    at least one of its copies has something to draw. Without a second copy that
    would change nothing here, because no other pair is left.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** This dataset holds no quote. The 93 datasets hold 88
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
