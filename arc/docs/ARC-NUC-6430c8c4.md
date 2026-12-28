# ARC-NUC-6430c8c4 -- The Cells Empty Above and Below the Wall

Progress record for ARC training puzzle `6430c8c4`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/6430c8c4.json`](../data/training/6430c8c4.json) |
| Instruction dataset | [`dataset.6430c8c4.json`](../dataset/dataset.6430c8c4.json): the puzzle's 4 original training pairs and its test pair, 15 instances, three per pair; one rule decides each object's kind from its cells, its holes and its height; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the subscript with two axes of [NUC 180](../../docs/nuc-0180.md), the `min of` and `max of` of [NUC 75](../../docs/nuc-0075.md), the membership test of [NUC 97](../../docs/nuc-0097.md), the plural description of [NUC 228](../../docs/nuc-0228.md), the quantifier guard of [NUC 206](../../docs/nuc-0206.md), the quantifiers of [NUC 62](../../docs/nuc-0062.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two are suggested, not applied: remark on a list of places that contradicts its object's cells, and make the time that OpenCode has to reach the workbench a setting |
| Solver runs | 12 local runs of `agentic` on 28-Dec-2026 (UTC): 11 exact matches, the scored run among them, and one that never reached the model |
| Updated | 28-Dec-2026 |

## Puzzle

Every training input shows two panels of 4 rows and 4 columns, one above and one
below a wall, with a figure of one color in each. The output is one panel. It is
filled, in another color, wherever both figures leave their panel empty. This is
the transformation of [`1b2d62fb`](ARC-NUC-1b2d62fb.md), whose panels stand side
by side.

`/arc-dataset` chose this puzzle by default, among the 337 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36. Of the available puzzles with that
count, this one, `99b1bc43` and `ce4f8723` have the fewest cells in total, 208,
and this one has the lowest ID.

## Gestalt overview

- **Whole grid.** Each input shows two equal panels, one above the other, with a
  wall between them. Each output shows a single panel.
- **Figures.** One figure in each panel, with all its cells whether they touch
  or not, and the wall.
- **Relations.** The two panels have one size, so every place in one has a
  counterpart in the other, five rows away. A figure and the cells that it
  leaves empty fill its panel.
- **Change.** The lower panel slides up over the upper one, and only the space
  that both figures leave empty remains, in another color. There are 1,024 ways
  to turn or mirror each panel and to choose which cells to fill by the figures
  that cover them. Only this one gives all four training outputs, and no other
  gives more than one.
- **World model.** Three objects, the two figures and the wall. The big picture
  was enough, so nothing finer is needed. Whole masks laid over each other only
  ever show cells that a figure covers, never those that neither covers. The
  whole grid as one object has to list its empty cells, which is the grid once
  more, and its rule relates no objects to each other. The output is made of
  empty cells, so each figure also lists its holes, but it stays one object.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one of the two figures, with all its cells, or the wall. It takes the
standard entries without `kind`, and `holes`, the `[column, row]` places of the
cells that a figure leaves empty in its panel, counted from the corner of the
grid:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, holes: list):

$Object.kind is l9100 if $Object.volume@first + $Object.holes.length is canvas_width * (canvas_height - 1) / 2 else l3058 if $Object.height@first is 1 and $Object.volume@first is canvas_width else unknown

if $Object.kind is not l9100 and $Object.kind is not l3058 and any other in Object: other.kind is not unknown:
    throw 'Object {{$Object.id}} must be the wall or fill a panel together with its holes'

if $Object.kind is l9100:
    $Object.holes is $Object.holes@first.map(hole => [hole[0], hole[1] % ((canvas_height + 1) / 2)])
    $Object.points is those hole in $Object.holes: all figure in Object if figure.kind is l9100: hole in figure.holes
    $Object.fill_color is 3
    $Object.x is min of $Object.points[:, 0]
    $Object.y is min of $Object.points[:, 1]
    $Object.width is max of $Object.points[:, 0] - $Object.x + 1
    $Object.height is max of $Object.points[:, 1] - $Object.y + 1
    $Object.volume is $Object.points.length
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** An object whose cells and holes together fill one panel is a
  figure, `l9100`, a single shape. One that is one row high and as wide as the
  canvas is the wall, `l3058`, a horizontal line. Any other object is `unknown`.
  The rule is that of `1b2d62fb`, turned on its side.
- **Why the holes decide.** The output is made of empty cells, which no measured
  number holds. The solver measures an object's volume, so a hole too many or
  too few contradicts it.
- **Validation.** Every object must be the wall or a figure that fills its panel
  with its holes. Any other object would drop out unnoticed, and the holes of
  the other figure would become the output. The rule refuses nothing where no
  object fits the canvas, which spares most of the solver's practice copies.
- **Transformation.** The holes of the lower figure move up by a panel and the
  wall. Each figure then becomes the holes that every figure has, and its place,
  its box and its volume follow from them. The wall gives up its cells.
- **What is new.** The box needs no callback. In `min of $Object.points[:, 0]`,
  the subscript takes the column of every point at once, where five earlier
  datasets write `points.min(point => point[0])` or the like.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the worker compared

All of these rule sets give the four training outputs. The worker counted their
tokens with a script of its own, not with the runtime's lexer:

| Rules | Tokens | Why not taken |
| --- | --- | --- |
| As they are | 235 | |
| The box by callbacks, as in `1b2d62fb` | 247 | same states, longer |
| `filter` and `includes` instead of `those` and `in` | 245 | same states, longer |
| Targets with leading dots, as in [NUC 188](../../docs/nuc-0188.md) | 226 | same states, but every dataset names `$Object` |
| Holes counted from the panel's corner, as in `f2829549`, with `those` | 216 | no rule would say how the panels meet |
| Only the upper figure drawn | 221 | wrong pictures when a figure is described in pieces |
| Each object lists its own cells | 191 | goes through a panel cell by cell |

So the rules are not the shortest that work. The shorter ones move the slide of
the panel out of the rules, go down to single cells, or fail on pieces.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. In the
first row one thing is wrong with a grid's description. In the second each grid
is divided at random into objects, each described by its own cells:

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 1,978 | 459 | 824 | 18 | 677 |
| Random divisions, 500 per grid | 2,000 | 959 | 0 | 1,041 | 0 |

Without the validation rule, 1,016 of the 1,978 descriptions and 959 of the
2,000 divisions would give a wrong output. The solver's measuring accepts 175 of
the 459 refused descriptions, so only the rules refuse them. Of the 677 wrong
outputs, 8 leave out a figure, and 669 list as many holes as they should, but in
wrong places. On a training pair the checks of the solver's workbench notice all
but 57 of the 677.

### Checks

The dataset brought one new form to the [dataset grammar](../arc.ebnf): a
`subscript` may now start with `:` and a comma, as in `[:, 0]`. A throwaway
recognizer derives all 958 programs of the 68 datasets from the grammar, and at
least one of them needs each alternative, optional part, and repetition of its
syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input masks merge to its input without overlap and its output masks to
its output, where both figures draw the same space, and all 15 input states and
all 15 output states come out again. So do the stored input and output states of
all 68 datasets, 700 of 700 each. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 64th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `67e8384a`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 28-Dec-2026 17:33 | 0 | 0, an exact match | 249.4s | 20 | 360,873 and 5,866 | $0.0107 |
| `further1` | 28-Dec-2026 17:37 | 0 | 0, an exact match | 185.0s | 24, 2 refused | 682,253 and 5,323 | $0.0136 |
| `further2` | 28-Dec-2026 17:37 | 0 | 0, an exact match | 183.8s | 22, 1 refused | 483,841 and 5,494 | $0.0067 |
| `further3` | 28-Dec-2026 17:40 | 0 | 0, an exact match | 149.3s | 20, 1 refused | 404,176 and 5,151 | $0.0083 |
| `further4` | 28-Dec-2026 17:40 | 0 | 0, an exact match | 174.5s | 19 | 345,031 and 9,951 | $0.0109 |
| `further5` | 28-Dec-2026 17:43 | 0 | 0, an exact match | 159.7s | 18 | 318,511 and 4,886 | $0.0072 |
| `further6` | 28-Dec-2026 17:43 | 0 | 0, an exact match | 236.2s | 28, 5 refused | 834,319 and 20,894 | $0.0134 |
| `further7` | 28-Dec-2026 17:46 | 0 | 0, an exact match | 149.6s | 21, 1 refused | 578,949 and 5,208 | $0.0094 |
| `further8` | 28-Dec-2026 17:47 | 1 | unknown, never reached the model | 104.0s | 0 | none | none |
| `further9` | 28-Dec-2026 17:48 | 0 | 0, an exact match | 181.2s | 25 | 294,113 and 5,216 | $0.0063 |
| `further10` | 28-Dec-2026 17:49 | 0 | 0, an exact match | 158.5s | 25, 2 refused | 418,969 and 5,676 | $0.0080 |
| `further11` | 28-Dec-2026 18:01 | 0 | 0, an exact match | 76.4s | 19, 1 refused | 323,810 and 5,156 | $0.0081 |

Each run was
`bun --no-env-file run agentic 6430c8c4 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `c436dfa3` (`nucleoid 1.0.0`), and no dataset changed
during them. The dataset grammar, which the agent can read, already had its new
form. The solver offers its model every instruction dataset, this one with its
annotated test pair included, as the ARC instructions intend at this stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time. `further8` failed before it asked the model
anything. The host has two throttled processors, which the test suites of other
sessions kept busy, and OpenCode did not reach the workbench within its 30
seconds. The run says nothing about the dataset, and `further11` was made in its
place.

In the eleven runs that reached the model, the agent read this dataset and at
least one of its siblings `1b2d62fb`, `94f9d214` and `f2829549`. In every run it
used this dataset's rules without a change. They leave each practice copy
`unknown`, so no copy was drawn, and the practice pair passed with nothing to
compare.

In `further6` the agent gave two wrong lists of holes, both for lower figures of
training pairs. One left out the panel's empty top row, and one named two
covered cells in place of a hole. The workbench measured both figures and
accepted them. The validation rule refused them, because cells and holes did not
fill a panel, and the agent corrected each list. Every list for the test input
was right. The other refused calls were three with a wrong box in the same run,
and in six other runs a step too early or a practice copy asked for twice.

## Open items

- **Misplaced holes go unnoticed on the test input.** The rules hold the number
  of holes against the volume, not their places, and the workbench does not
  compare them either. Offline, with a training pair in place of the test input,
  a covered cell listed as a hole raised no check and gave a wrong output.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, beside
    `misdescribed`, remark on a list of `[column, row]` places that names a
    place twice, or that mixes cells its object covers with cells it leaves
    empty. This notices 664 of the 677 wrong outputs above, among them all 57
    that the training checks miss. It raises no false alarm on the 107 such
    lists of the nine datasets that have them.
  - The records of `f2829549`, `94f9d214` and `1b2d62fb` suggest a check for
    `holes` alone: they must not overlap the object's cells, and together the
    two must fill a rectangle. It notices 669 of the 677. But it raises 12 false
    alarms in `f2829549` and `fafffa47`, whose holes are counted from the corner
    of a panel, unless it first moves them there.
- **A busy host can stop a run before it starts.** OpenCode has 30 seconds to
  reach the workbench, a fixed limit, and `further8` needed longer.
  - Suggested, not applied: in `arc/agentic/src/conductor/opencode-worker.ts`,
    let the conductor's options set `connectLimit`.
- **One way to encode a practice copy is refused.** Of 64 copies that the worker
  built, the rules leave 62 undrawn and refuse 2: the first pair turned by a
  quarter, when its holes are listed for the five rows above or below the middle
  one. No run met this, and one other pair is all the solver needs.
- **A shorter spelling for five older datasets.** `min of $Object.points[:, 0]`
  can stand for the callbacks in the boxes of `0520fde7`, `1b2d62fb`,
  `94f9d214`, `f2829549` and `fafffa47`. This round left them as they are.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 68 datasets hold 74 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
