# ARC-NUC-3428a4f5 -- Where the Two Pictures Differ

Progress record for ARC training puzzle `3428a4f5`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/3428a4f5.json`](../data/training/3428a4f5.json) |
| Instruction dataset | [`dataset.3428a4f5.json`](../dataset/dataset.3428a4f5.json): the puzzle's 4 original training pairs and its 2 test pairs, 18 instances, two pictures and a line per pair; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the plural description of [NUC 228](../../docs/nuc-0228.md), the counting quantifier `exactly 1 … in` of [NUC 176](../../docs/nuc-0176.md), the integer ranges of [NUC 148](../../docs/nuc-0148.md), the noun queries of [NUC 75](../../docs/nuc-0075.md), the subscripts with two axes of [NUC 180](../../docs/nuc-0180.md), the membership tests of [NUC 97](../../docs/nuc-0097.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; three suggestions of earlier records come up again: compare a drawing with the list in its state, keep a practice pair only with a right picture, and compare a list of places with the cells, as in the records of [`a3df8b1e`](ARC-NUC-a3df8b1e.md), [`bd4472b8`](ARC-NUC-bd4472b8.md), and [`99b1bc43`](ARC-NUC-99b1bc43.md); two small ones are new: count an answer of `components` that repeats, and refuse rules that define nothing |
| Solver runs | 11 local runs of `agentic` on 31-Dec-2026 (UTC): the scored run and ten further runs, all exact matches; `further8` submitted over an open check |
| Updated | 31-Dec-2026 |

## Puzzle

Each training input is a grid of 13 rows and 5 columns. A line of color 4 fills
the middle row, with a picture of color 2 above it and another one below it. The
output is a single picture of 6 rows and 5 columns, the size of one half. A
place turns 3 where exactly one of the two pictures has a cell. It stays empty
where both have one, and where neither has.

This is the change of [`99b1bc43`](ARC-NUC-99b1bc43.md), whose halves are
smaller, 4 by 4 cells.

`/arc-dataset` chose this puzzle by default, among the 293 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix, 65 cells, is the smallest among them, and no other puzzle
shares it. All its training matrices have 380 cells.

## Gestalt overview

- **Whole grid.** The input is a tall sheet that a full line cuts in half. The
  output is one half, in one new color.
- **Figures.** Two loose pictures and the line between them. A picture falls
  into 2 to 7 pieces, but it reads as one, because the line sets it apart.
- **Relations.** The two pictures are equals in the same frame, one on each side
  of the line. What counts is whether they agree at a place.
- **Change.** The two halves are laid on each other. What both pictures have
  cancels out, what one has alone stays in color 3, and the line vanishes.
- **World model.** Three whole objects, the two pictures and the line. Two whole
  pictures that slide onto each other fell short: merged masks only add cells
  and never tell which ones both pictures have. So each object also lists its
  cells. Nothing finer was needed.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's two test pairs, which the same rules annotate.
Besides the six standard entries the class takes `color` and `points`, the
places of the object's cells as `[column, row]`:

```nuc
$Object.kind is l3058 if $Object.color@first is 4 else l9100

if $Object.kind is l9100 and (canvas_height - 1) / 2 in $Object.y@first..<$Object.y@first + $Object.height@first or $Object.points@first.length is not $Object.volume@first:
    throw 'Object {{$Object.id}} must be the line of color 4 or lie on one side of the middle row, with one point per input cell'

if $Object.kind is l9100:
    $Object.panel_points is $Object.points@first.map(point => [point[0], point[1] % Math.ceil(canvas_height / 2)])
    $Object.color is 3
else:
    $Object.panel_points is []

$Object.points is those point in $Object.panel_points: exactly 1 picture in Object: point in picture.panel_points

$Object.x is min of $Object.points[:, 0]

$Object.y is min of $Object.points[:, 1]

$Object.width is max of $Object.points[:, 0] - $Object.x + 1

$Object.height is max of $Object.points[:, 1] - $Object.y + 1

$Object.volume is $Object.points.length
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l3058` is the line, the object of color 4, and `l9100` a picture,
  any other object.
- **Check.** A picture must lie on one side of the middle row, since the change
  would lay one that crosses it on itself. Each object needs one point for each
  of its cells.
- **Change.** The case lays both pictures into the frame of the output. One
  statement about all objects then says what each one draws, the places that
  exactly one picture has. So each picture draws the cells that it has alone,
  and no cell is drawn twice. The box and the volume measure what is left. The
  line draws nothing.
- **Rounding.** `Math.ceil` changes nothing on 13 rows. It serves the solver's
  practice copies, which stand on 14.
- **Quotes.** One, the message of the check. Its bare spelling is a
  `SyntaxError`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

The [dataset grammar](../arc.ebnf) gained one form, a value `in` a range. So far
it knew only `not in` a range. In `relational`, the two spellings now share one
alternative: `'not'? 'in' ( range | additive )`. All 1,657 programs of the 112
datasets derive from the grammar, and each of its 125 narrowings refuses at
least one of them.

### What the training pairs leave open

Of 256 ways to turn or mirror the two halves and to paint a place by the
pictures that have a cell there, this one gives all four outputs, and no other
gives even one.

The pairs do not show:

- **Other colors.** The rules take pictures in any color but 4. A line in
  another color is refused.
- **A picture in color 4.** The rules take it for the line, so the output comes
  out wrong without a refusal.
- **Halves of another size.** The rules hold for them.
- **A line from top to bottom.** Refused.
- **Three pictures between two lines.** Not refused, and the third picture lands
  in a wrong place.

### What the worker compared

| Rule set | Why not |
| --- | --- |
| Kind by color, one statement for all objects | taken |
| The rules of `99b1bc43` | only 4 of the 12 practice copies can be drawn |
| Kind by place in the newest form | the turned line of a practice copy counts as a third picture |
| Line told by filling its box | takes a full or thin picture for the line |
| The statement about all objects inside the case | holds in only 3 of the 6 orders of the statements there |
| No list of the moved places | one statement less, but the move is said twice |
| Counting cells instead of pictures | speaks of cells, not of pictures |

### What the rules do with other input

The rules refuse all 371 divisions of the training grids in which an object
reaches across or into the line. The other 210 give the right output. Of 500
descriptions with one thing wrong the rules refuse 183, and 207 still give the
right output. The solver notices 4 of the others on any input, and 72 more only
by the output of a training pair. It misses 34, each with one point in a wrong
place.

The caller ran the rules on 118 random boards of its own, 55 of them with halves
of another size and 10 with only one picture. All 226 pictures came out as the
caller's own reading expects.

### Checks

The worker fixed every rule before it read the test pairs and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff.

The training pairs are the puzzle's, and every pair's masks merge to its input
and to its output. All 18 input states and all 18 output states come out again,
and so do the stored input and output states of all 112 datasets, 1,198 of 1,198
each. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). On its 288 pages no text overlaps another or
leaves its frame. The puzzle joined the **ARC Benchmark** workflow's list, as
its 108th puzzle, and became the default in `arc/agentic/arc.config.json`, in
place of `75b8110e`.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 31-Dec-2026 14:22 | 0 | 0, an exact match | 207.4s | 23 | 646,180 and 24,632 | $0.0193 |
| `further1` | 31-Dec-2026 14:25 | 0 | 0, an exact match | 313.8s | 92, 8 refused | 4,235,774 and 31,111 | $0.0383 |
| `further2` | 31-Dec-2026 14:27 | 0 | 0, an exact match | 208.8s | 29, 6 refused | 923,808 and 19,253 | $0.0169 |
| `further3` | 31-Dec-2026 14:31 | 0 | 0, an exact match | 303.8s | 47, 14 refused | 1,963,996 and 30,217 | $0.0217 |
| `further4` | 31-Dec-2026 14:33 | 0 | 0, an exact match | 155.9s | 26, 3 refused | 693,083 and 14,138 | $0.0127 |
| `further5` | 31-Dec-2026 14:36 | 0 | 0, an exact match | 157.0s | 22, 3 refused | 527,477 and 13,689 | $0.0157 |
| `further6` | 31-Dec-2026 14:37 | 0 | 0, an exact match | 157.7s | 32, 7 refused | 1,091,039 and 11,800 | $0.0192 |
| `further7` | 31-Dec-2026 14:39 | 0 | 0, an exact match | 282.1s | 60, 5 refused | 1,444,792 and 18,237 | $0.0224 |
| `further8` | 31-Dec-2026 14:44 | 0 | 0, an exact match | 147.4s | 37, 6 refused | 1,273,434 and 10,284 | $0.0147 |
| `further9` | 31-Dec-2026 14:45 | 0 | 0, an exact match | 121.1s | 21, 1 refused | 498,360 and 10,614 | $0.0127 |
| `further10` | 31-Dec-2026 14:47 | 0 | 0, an exact match | 120.8s | 28, 3 refused | 646,591 and 9,253 | $0.0087 |

Each run was
`bun --no-env-file run agentic 3428a4f5 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `7afbd175` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pairs included, as the ARC instructions intend at this
stage. It solves the first of the two test pairs.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**All eleven runs are exact matches.** In ten of them, every drawing for the
test input was right as well. `further8` drew one picture with four cells too
many and submitted over the solver's open check. The output is right all the
same, since the other picture has these four cells, in the same color.

**Ten runs ended with the dataset's rules**, apart from the names of the kinds,
which the solver changes in its examples. `further3` wrote its own version after
the check had refused two of its practice copies. It also folds the pictures
along the middle column, which this puzzle never needs. Four of its attempts
failed on `is` in the body of `the point in Object: …`.

**Three runs drew cells of the other picture.** In `further6`, `further7`, and
`further8`, one picture for the test input came out with one or four cells too
many, 16 times in all. Each of these cells belongs to the other picture, and the
list in the drawing's own state holds the right ones. The solver refused all 16
for a wrong measure, such as the volume, but did not name the cells. `further6`
needed six tries before the right one. `further7` sent the same drawing seven
times and was started over in a new session. `further8` gave up after three.

**Practice helped little.** Of 24 drawings of the turned pictures, 6 passed. The
solver kept 12 training pairs, and in 8 of them no picture was right: the turned
line draws nothing, which passes, and one passed copy is enough. The agent
listed wrong cells for 14 of 36 copies, though for none of the training and test
objects. It lost 12 more descriptions to an error. The dataset's check refused
seven of them, and the other five lacked only their last parenthesis.

**`further1` used up a whole turn on the parts of the grids.** It called
`components` 54 times with ever new settings, and 31 of the answers held the
same parts as an earlier one for the same grid. The turn ended at its limit of
60 steps. The next one sent all rules as a single text. Nucleoid reads this as a
list and defines nothing, but the solver accepted it, and the right rules came
only 13 calls later. The run cost $0.0383 of the $0.2023 for all eleven.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **A drawing that contradicts the list in its state.** Suggested, not applied,
  as in the record of [`a3df8b1e`](ARC-NUC-a3df8b1e.md): in
  `arc/agentic/src/workbench/findings.ts`, let `misdrawn` compare the two, and
  name the cells that are too many or missing. This would name one to four cells
  in the 16 refused drawings above.
- **Practice pairs that pass without a right picture.** Suggested, not applied,
  as in the record of [`bd4472b8`](ARC-NUC-bd4472b8.md): in `outcome` of
  `arc/agentic/src/workbench/progress.ts`, keep a pair only when a copy with
  cells to draw has passed. Here this concerns 8 of 12 pairs.
- **Descriptions of practice copies.** Suggested, not applied, as in the record
  of [`99b1bc43`](ARC-NUC-99b1bc43.md): in `findings.ts`, let `misdescribed`
  compare a list of places with the object's cells, and let the agent correct a
  copy. Today a missing parenthesis costs a whole pair, 14 times in the 506 runs
  that this loop has made so far.
- **`components` without a new answer.** Suggested, not applied: in
  `arc/agentic/src/workbench/workbench.ts`, let `count` also take a call of
  `components` as a repeat when its answer holds the same parts as an earlier
  one for the same grid. This is rare: only one other run of the 506, of
  [`995c5fa3`](ARC-NUC-995c5fa3.md), has such a row.
- **Rules that define nothing.** Suggested, not applied: in
  `arc/agentic/src/workbench/tools/modeling.ts`, let `define` refuse a
  declaration that is only a list or a text. This was the only such call among
  the 948 of `define` so far.
- **A message of Nucleoid.** `$Object.line is the point in Object: $Object.kind
  is K1` raises `ReferenceError: is is not defined`. The body of an assigned
  description does not know the comparison `is`, as the record of
  [`cf98881b`](ARC-NUC-cf98881b.md) says of quantifiers. With `==` and quotes,
  or with the whole description in parentheses, it works.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** The 112 datasets hold 103 quotes, one of them in
  this dataset, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
