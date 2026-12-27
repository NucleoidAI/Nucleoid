# ARC-NUC-3618c87e -- The Caps Fall Through Their Posts

Progress record for ARC training puzzle `3618c87e`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/3618c87e.json`](../data/training/3618c87e.json) |
| Instruction dataset | [`dataset.3618c87e.json`](../dataset/dataset.3618c87e.json): the puzzle's 3 original training pairs and its test pair, 11 instances; one rule decides each object's kind from its color; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the counting quantifiers of [NUC 176](../../docs/nuc-0176.md), the count description of [NUC 235](../../docs/nuc-0235.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated messages of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two are suggested, not applied: refuse an implementation that leaves out a constructor argument, and refuse rules in which a kind has the same name as an object that a rule binds |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a 5 by 5 grid with a gray ground: a full bottom row that
carries one or two posts of one cell. A blue cap stands on each post. In the
output every cap has fallen through its post to the bottom row, where it takes
the place of a gray cell. The posts stay.

`/arc-dataset` chose this puzzle by default, among the 358 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 25, and among the puzzles that tie with it
on that measure, its training matrices have the fewest cells in all, 150.

## Gestalt overview

- **Whole grid.** Each input shows a gray ground along the bottom edge, with
  blue caps on its posts. Each output shows the same ground with the caps in its
  bottom row.
- **Figures.** The ground with its posts, and each cap.
- **Relations.** Each cap stands on a post, and the posts stand on the bottom
  row.
- **Change.** The caps fall through their posts to the bottom row, and each one
  replaces a gray cell there.
- **World model.** One object for the ground with its posts, and one for each
  cap. The whole grid as one object fell short, because a part of it stays while
  the others fall, and the state of one object cannot say which. All caps as one
  object would fit the pairs, since the posts are equally high, but nothing in
  the pairs says that the caps fall as one. On a made-up grid with posts of two
  heights, such rules drew a wrong picture without an error.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is the ground with its posts, or one cap. It takes the standard entries
without `kind`, and its `color`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l7544 if $Object.color is 1 else l2425 if $Object.color is 5 else unknown

if $Object.kind is l7544 and $Object.volume@first is not 1:
    throw 'Cap {{$Object.id}} must be a single cell'

if $Object.kind is l2425 and not exactly 1 ground in Object: ground.kind is l2425:
    throw 'Ground {{$Object.id}} must be the only ground on its canvas'

if $Object.kind is l7544:
    $Object.y is canvas_height - 1

if $Object.kind is l2425:
    $Object.volume is $Object.volume@first - (count cap in Object: cap.kind is l7544)

if $Object.kind is not l7544 and $Object.kind is not l2425:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, validation rules check
what the kinds assume, and only then does the kind transform the object.

- **Kinds.** An object in color 1 is a cap, `l7544`, a single point as in
  `d037b0a7`. One in color 5 is the ground with its posts, `l2425`, a new kind.
  Every training pair shows the same two colors, so an object in any other color
  stays `unknown`.
- **Why the color decides.** The number of cells tells the two apart as well,
  but a post that is described as an object of its own would then be a cap and
  fall. By its color it is a second ground, which the rules refuse.
- **Transformation.** A cap's row becomes the bottom row. A fall of two rows
  would fit the pairs as well, but only because every post is one cell high. The
  ground keeps its box and gives up one cell for each cap. An object of neither
  kind gives up all its cells and is not drawn.
- **Validation.** A cap must be a single cell, because the bottom row fits only
  an object that is one row high, and because the ground gives up one cell for
  each cap. A ground must be the only one on its canvas, because every ground
  gives up a cell to every cap.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. The first
row has one thing wrong with a grid's description. The second divides the three
grids into objects of one color each in every other way, each described by its
own numbers:

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 480 | 88 | 113 | 0 | 279 |
| Every other one-color division | 3,708 | 3,708 | 0 | 0 | 0 |

Without the rule for the ground, 1,954 of the 3,708 divisions give a wrong
output, and without the rule for a cap 2 do. The solver's workbench measures the
objects itself. It refuses 228 of the 279 wrong outputs and keeps a check open
for 21 more. The other 30 leave out one argument of an implementation.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 644 programs of the 47
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 11
input states and all 11 output states come out again. So do the stored output
states of all 47 datasets, 472 of 472. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 43rd puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `f76d97a5`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 08:42 | 0 | 0, an exact match | 83.0s | 23, 2 refused | 296,603 and 6,653 | $0.0053 |
| `further1` | 27-Dec-2026 08:44 | 0 | 0, an exact match | 71.5s | 21, 1 refused | 242,706 and 4,781 | $0.0050 |
| `further2` | 27-Dec-2026 08:44 | 0 | 0, an exact match | 88.7s | 20, 1 refused | 217,695 and 3,628 | $0.0036 |
| `further3` | 27-Dec-2026 08:44 | 0 | 0, an exact match | 91.0s | 20, 1 refused | 225,692 and 4,635 | $0.0038 |
| `further4` | 27-Dec-2026 08:44 | 0 | 0, an exact match | 142.1s | 39, 12 refused | 478,332 and 9,855 | $0.0075 |
| `further5` | 27-Dec-2026 08:44 | 0 | 0, an exact match | 145.3s | 40, 13 refused | 474,802 and 8,986 | $0.0083 |

Each run was
`bun --no-env-file run agentic 3618c87e --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `fe06cb46` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In `further4` and `further5` it named the kinds itself, `cap` and `ground`. The
rules bind objects under the same two names, so `ground.kind is ground` compared
a kind with the object itself, and the rules refused the only ground of the
first pair. Both agents then sent the same rules ten more times, and the
workbench refused them each time. The solver started both over, and then they
used this dataset's rules. In all six runs the agent drew the turned copy of a
ground wrong, five times whole and once with only two cells, so the workbench
left that copy out.

## Open items

- **A kind can have the name of a bound object.** The rules bind an object as
  `ground` and one as `cap`, and an agent that names the kinds itself may choose
  the same words. Offline, this dataset's rules with the kinds renamed to `cap`
  and `ground` refuse all three training pairs. Renamed to `point` and `base`,
  or with other bound names, they give the right states. The workbench's
  `define` runs the rules without any object, so it does not notice.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `define` refuse rules in which a kind has the same name as an object
    that a rule binds.
- **A left-out argument goes unnoticed.** The workbench compares only numbers,
  so a property that is `null` is never compared.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Seven earlier records suggest the same change.
- **Quote-free spellings.** The messages of the two validation rules are this
  dataset's only quotes. The 47 datasets hold 62 in all, and none has an
  accepted bare spelling. The Rejected [NUC 279](../../docs/nuc-0279.md)
  proposed them.
