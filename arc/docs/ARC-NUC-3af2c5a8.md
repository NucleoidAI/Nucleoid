# ARC-NUC-3af2c5a8 -- Mirror a Drawing Over Two Edges

Progress record for ARC training puzzle `3af2c5a8`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/3af2c5a8.json`](../data/training/3af2c5a8.json) |
| Instruction dataset | [`dataset.3af2c5a8.json`](../dataset/dataset.3af2c5a8.json): the puzzle's 3 original training pairs and its test pair, 4 picture instances, one per pair; the rules mirror the whole drawing over the right and the bottom edge of its grid; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the item words of [NUC 95](../../docs/nuc-0095.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); the dataset holds no quote, and no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the other datasets' quotes |
| Solver changes | None applied; one is suggested, not applied: hold a drawing that grows to the mirror images that all training drawings show |
| Solver runs | 11 local runs of `agentic` on 29-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 29-Dec-2026 |

## Puzzle

Each training input is a grid of 3 rows and 4 columns with one drawing in a
single color. The output is twice as wide and twice as high. It shows the grid
as it is in the top left, and mirrored over its right edge, over its bottom
edge, and over both.

`/arc-dataset` chose this puzzle by default, among the 323 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 48.

## Gestalt overview

- **Whole grid.** An input is one small picture. The output is a picture twice
  as wide and high, which reads the same from the left and the right, and from
  the top and the bottom.
- **Figures.** One drawing in each input: a ring, a loop with a tail, and a
  corner. In the outputs they become four rings that touch, one symmetric
  outline, and a frame.
- **Relations.** Every drawing reaches the right and the bottom edge of its
  grid. Its mirror images join on there.
- **Change.** The grid stays in the top left and is unfolded over these two
  edges.
- **World model.** One object per grid, the whole drawing. The big picture says
  everything, so nothing finer is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is the whole drawing, whether or not its cells touch. It takes the
standard entries without `kind`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if canvas_width >= $Object.x + $Object.width@first and canvas_height >= $Object.y + $Object.height@first else unknown

if $Object.kind is l9100:
    $Object.mirror_directions is [right, down]
    $Object.width is 2 * (canvas_width - $Object.x)
    $Object.height is 2 * (canvas_height - $Object.y)
    $Object.orientation is 0
    $Object.volume is 4 * $Object.volume@first
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** A drawing that lies on its grid is mirrored, `l9100`. Class and kind
  are those of [`dataset.62c24649.json`](../dataset/dataset.62c24649.json) and
  [`dataset.67e8384a.json`](../dataset/dataset.67e8384a.json), which mirror
  square grids in the same way.
- **Size.** The mirror lines are the grid's edges, so the new width and height
  follow from the grid and from the drawing's place. The volume is four times
  the old one.
- **Orientation.** This statement is new against those two datasets. The corner
  of the third pair points somewhere, but its four copies form a frame, which
  points nowhere.
- **Validation.** None. A drawing that stops short of an edge is mirrored
  correctly all the same, so nothing can break.
- **Quotes.** None.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

The picture is settled. Each quarter of the output could be any of eight turns
and mirror images of the input. Of the 4,096 combinations only this one fits all
three pairs.

The mirror lines are not settled, because every training drawing reaches the
right and the bottom edge of its grid. The grid's edges, the drawing's own
edges, and the edges of each connected piece all fit. The dataset takes the
grid's edges. In the first pair the drawing leaves the left column of its grid
empty, and the output leaves its last column empty, as the mirror image of a
whole grid does. The other two readings need a second rule for that column. The
caller had reached the same reading, and the same open question, before the
handoff.

### What the worker compared

| Formulation | Why not taken |
| --- | --- |
| Mirrored over the grid's edges, for any drawing on its grid | taken |
| The same without the statement on the orientation | keeps the corner's orientation for the frame |
| Only for a drawing that reaches both edges | right for 27 of 1,095 divisions of the drawings |
| Mirrored over the drawing's own edges | right for 27 of these divisions |
| A validation rule that asks for both edges | refuses drawings that are mirrored correctly, two practice copies among them |

### What the rules do with other input

The worker divided the three drawings into objects in every possible way, 1,095
in all. The rules give the right output for each of them.

It also ran the rules on 181 descriptions with one thing wrong. 61 still give
the right output, 37 state only a wrong volume or none, 81 draw nothing, and 2
draw a wrong picture. The solver notices 127 of the 181 by measuring the
object's cells, both wrong pictures among them.

The caller ran the rules on 150 random drawings of its own, on grids of up to 6
rows and columns, divided into one to three objects each. Every one of the 278
output states measures its part of the mirrored picture.

### Checks

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. The worker fixed every rule before it read
the test pair and changed none afterwards.

The [dataset grammar](../arc.ebnf) already covers this dataset, so it stays as
it was. A throwaway recognizer derives all 1,167 programs of the 82 datasets
from it, and at least one of them needs each alternative, optional part, and
repetition of its syntax rules.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 4 input states and all 4 output states come out again, and so do the
stored input and output states of all 82 datasets, 855 of 855 each. No hint was
given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 78th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `2dee498d`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 29-Dec-2026 20:01 | 0 | 0, an exact match | 116.6s | 17 | 191,053 and 1,999 | $0.0046 |
| `further1` | 29-Dec-2026 20:15 | 0 | 0, an exact match | 154.0s | 24, 1 refused | 355,153 and 2,994 | $0.0083 |
| `further2` | 29-Dec-2026 20:18 | 0 | 0, an exact match | 88.4s | 18 | 209,799 and 2,014 | $0.0060 |
| `further3` | 29-Dec-2026 20:21 | 0 | 0, an exact match | 140.5s | 18 | 209,539 and 2,014 | $0.0059 |
| `further4` | 29-Dec-2026 20:23 | 0 | 0, an exact match | 72.0s | 19, 1 refused | 300,040 and 3,202 | $0.0067 |
| `further5` | 29-Dec-2026 20:24 | 0 | 0, an exact match | 91.7s | 27, 3 refused | 419,498 and 3,264 | $0.0090 |
| `further6` | 29-Dec-2026 20:25 | 0 | 0, an exact match | 92.1s | 18 | 215,668 and 2,015 | $0.0071 |
| `further7` | 29-Dec-2026 20:27 | 0 | 0, an exact match | 94.0s | 18 | 209,803 and 2,015 | $0.0067 |
| `further8` | 29-Dec-2026 20:28 | 0 | 0, an exact match | 95.1s | 18 | 215,296 and 1,973 | $0.0069 |
| `further9` | 29-Dec-2026 20:31 | 0 | 0, an exact match | 103.4s | 20 | 199,679 and 2,100 | $0.0058 |
| `further10` | 29-Dec-2026 20:37 | 0 | 0, an exact match | 151.3s | 26, 2 refused | 392,502 and 2,762 | $0.0119 |

Each run was
`bun --no-env-file run agentic 3af2c5a8 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `05d76872` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

In every run the agent read this dataset first and took over its rules
unchanged, apart from the name of the kind. It defined them once, and no
training pair failed. All 11 drawings of the test object show their input
mirrored as the rules say. The workbench refused 7 of 223 calls.

Eight runs drew their first practice copy correctly. The other three,
`further1`, `further5`, and `further10`, skipped all three practice pairs. Each
of their nine practice drawings had too few cells, and the workbench accepted
none of them.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **A wrong drawing could pass.** The state names the two directions, but the
  workbench compares a drawing only with the size and the volume. Offline, the
  caller filled the four quarters of each training output in every way with the
  grid as it is, mirrored, or turned by half. Of the 750 wrong fillings, 510
  have the right size and volume. In the runs no wrong drawing passed.
  - Suggested, not applied, as in the record of
    [`67e8384a`](ARC-NUC-67e8384a.md): in
    `arc/agentic/src/workbench/findings.ts`, let `misdrawn` hold a drawing to
    the mirror images that all training drawings of its kind show, if at least
    three training pairs show them. This notices 504 of the 510. The check from
    the same record that the grid's own cells stay in place notices the other 6.
  - The check needs a limit that the earlier record does not have: it should
    judge only drawings that grow. [`a87f7484`](ARC-NUC-a87f7484.md) keeps
    patterns that look the same mirrored by chance. With one training pair left
    out at a time, the 82 datasets give 118 cases without the limit and 2 false
    alarms, both in that puzzle. With it, 52 cases are left and none is false.
- **A left-out argument goes unnoticed**, but no agent has left one out. The
  worker showed offline that the workbench takes a picture without its `y` to
  the end. Many earlier records suggest that `instances` refuse this. In the 176
  runs of this command so far that reached the model, none of the 3,095
  descriptions lacked an argument, so the change is no longer suggested.
- **The mirror lines** stay open for a drawing that stops short of the right or
  the bottom edge, as said above.
- **The blank last column of the first output** lies outside the frame that
  either canvas mode gives, so the solver composes that output one column
  narrower. The score crops both grids to their nonzero cells, so the difference
  is still 0.
- **Quote-free spellings.** This dataset holds no quote. The 82 datasets hold 80
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
