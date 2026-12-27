# ARC-NUC-46442a0e -- Four Quarter Turns Around a Corner

Progress record for ARC training puzzle `46442a0e`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/46442a0e.json`](../data/training/46442a0e.json) |
| Instruction dataset | [`dataset.46442a0e.json`](../dataset/dataset.46442a0e.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one per pair; one rule decides the picture's kind from its place and its box; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the prefix operator `max of` from [NUC 75](../../docs/nuc-0075.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the comparison `is` of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; three are suggested, not applied: hold a drawing to what every training drawing of its kind shows, limit how many datasets an agent opens before it defines its rules, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input shows one square picture of two or three colors that fills
its grid. The output is twice as wide and twice as high. It shows the picture
four times around the input's bottom right corner: as it is in the top left, and
a quarter turn further in each quarter that follows clockwise.

`/arc-dataset` chose this puzzle by default, among the 345 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36. Of the available puzzles with that
count, its training matrices have the fewest in total, 110.

## Gestalt overview

- **Whole grid.** Each input shows one square picture without an empty cell.
  Each output shows a square figure of twice its size, which looks the same
  after every quarter turn.
- **Figures.** One picture per input, 2 by 2 cells in the first training pair
  and 3 by 3 in the others.
- **Relations.** The four quarters of an output hold the same picture. Going
  clockwise from the top left, each is the one before it, turned by another
  quarter.
- **Change.** The picture turns around the bottom right corner of its grid and
  leaves a copy in each quarter. Of the 4,096 ways to fill the four quarters
  with a turn or a mirror image of the picture, only this one gives all three
  training outputs.
- **World model.** One object per grid, the whole picture. It turns as one, so
  nothing finer is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is the whole picture, every cell of its grid. It takes the standard
entries without `kind`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if canvas_width >= $Object.x@first + $Object.width@first and canvas_height >= $Object.y@first + $Object.height@first else unknown

if $Object.kind is l9100:
    $Object.orientations is [0, 90, 180, 270]
    $Object.width is 2 * max of [canvas_width - $Object.x@first, canvas_height - $Object.y@first]
    $Object.height is $Object.width
    $Object.x is canvas_width - $Object.width / 2
    $Object.y is canvas_height - $Object.height / 2
    $Object.volume is $Object.volume@first * $Object.orientations.length
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kinds.** An object that ends on its canvas is `l9100`, a single shape as in
  `a416b8f3`. Any other object is `unknown`.
- **Why the place decides.** An object that ends on its canvas lies above and to
  the left of the canvas's bottom right corner. Each of its four copies then
  keeps to a quarter of its own, and they share no cell. An object that is
  measured correctly always ends there, so the condition catches only a wrong or
  missing place or size. The worker also tried two conditions that ask for a
  square picture. Both fit the training pairs, but their rules double the
  object's own box, and so need a validation rule.
- **Transformation.** The output state is that of the figure which the four
  pictures form. `orientations` says how far each of them is turned, clockwise
  from the top left, under the name that `8e5a5113` uses. The figure is a square
  around the canvas's bottom right corner, so its side is twice the object's
  farther distance from there. The volume counts the cells of all four pictures.
  An object of no kind gives up its cells and is not drawn.
- **Validation.** There is no such rule, because an object that is measured
  correctly breaks no assumption of the others.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

No rule of this dataset throws an error. The worker ran the rules on wrong
descriptions of the three pictures, and on divisions of each picture into
objects that are described by their own cells.

| Descriptions | Number | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- |
| One thing wrong | 102 | 43 | 28 | 31 |
| The picture cut in another way | 21 | 21 | 0 | 0 |
| Every division of the first picture | 15 | 15 | 0 | 0 |
| Random divisions of the others, 500 each | 1,000 | 1,000 | 0 | 0 |

A division does no harm, because the rules turn every part about the same
corner. They also gave the right output for every choice of the pictures' cells
with the rest left empty, 1,037 grids, and for the pictures turned and set on
wider grids, 156 more.

The 31 wrong outputs have only a wrong volume, or none. The solver's workbench
refuses the 28 wrong volumes by measuring the picture. A missing volume changes
no drawing.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 862 programs of the 60
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 4
input states and all 4 output states come out again. So do the stored output
states of all 60 datasets, 633 of 633. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 56th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `1b2d62fb`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 17:52 | 0 | 0, an exact match | 73.3s | 78, 1 refused | 5,913,449 and 4,971 | $0.0341 |
| `further1` | 27-Dec-2026 17:53 | 0 | 0, an exact match | 51.5s | 21 | 293,378 and 2,582 | $0.0069 |
| `further2` | 27-Dec-2026 17:53 | 0 | 0, an exact match | 45.6s | 17 | 185,370 and 1,602 | $0.0056 |
| `further3` | 27-Dec-2026 17:53 | 0 | 0, an exact match | 47.2s | 20 | 191,250 and 2,231 | $0.0043 |
| `further4` | 27-Dec-2026 17:53 | 0 | 0, an exact match | 48.4s | 20 | 255,015 and 2,064 | $0.0052 |
| `further5` | 27-Dec-2026 17:53 | 0 | 0, an exact match | 47.1s | 21 | 283,562 and 1,774 | $0.0058 |

Each run was
`bun --no-env-file run agentic 46442a0e --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `bcc0ed9a` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In every run it used this dataset's rules without a change, and it drew one
synthesized copy, the first training picture turned by a quarter. The workbench
validated all six copies, but only five are right. In `further4` the agent gave
the turned copy the orientation 0 and drew four pictures that all stand alike.

In `run` the agent opened 59 of the 60 datasets before it defined its rules,
although its instructions tell it to leave unrelated ones unread. This accounts
for most of the run's calls, tokens and cost. Its one refused call executed the
rules on the test input before a pair was synthesized.

## Open items

- **A wrongly turned picture goes unnoticed.** The rules say how the four
  pictures are turned, and the model draws them. The workbench compares such a
  drawing only with the size and the volume of its state. Offline, each training
  pair in turn stood in for the test input, and every arrangement of turned and
  mirrored pictures was drawn as its output. The workbench noticed none of the
  4,365 wrong drawings.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` hold a drawing to what every training drawing of its kind shows.
    Two such traits are enough here: the input's cells stay in their place, and
    the figure looks the same after a quarter turn. Together they notice all
    4,365. They raised no false alarm on the training pairs of the datasets:
    with one pair left out at a time, its drawings had the trait in all 76 cases
    in which every other drawing of the kind had it. In the 137 runs since
    `4c4377d9` they would have raised an alarm at two copies, and both are
    wrong: that of `further4`, and one of `a416b8f3` that the workbench rejected
    as well.
- **An agent can read the whole library.** In 3 of these 137 runs the agent
  opened more than 30 datasets, while the median is 2. The 59 datasets of `run`
  took about 233,000 tokens of context. The solver's settings for Pi and Qwen
  Code put the model's context at 500,000, so an agent that did this with about
  twice as many datasets would run out of it.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/study.ts`, let
    `examples` open no more than about ten datasets before the agent has defined
    its rules.
- **A left-out argument goes unnoticed.** The workbench takes a picture without
  its volume to the end.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Fourteen earlier records suggest the same change.
- **Quote-free spellings.** This dataset holds no quote. The other 59 hold 71,
  and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
