# ARC-NUC-234bbc79 -- Close the Chain at Its Gray Cells

Progress record for ARC training puzzle `234bbc79`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/234bbc79.json`](../data/training/234bbc79.json) |
| Instruction dataset | [`dataset.234bbc79.json`](../dataset/dataset.234bbc79.json): the puzzle's 4 original training pairs and its test pair, 16 instances; one rule decides each object's kind from where its gray cells lie in its box; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the count description of [NUC 235](../../docs/nuc-0235.md), `flatMap` of [NUC 41](../../docs/nuc-0041.md), `sortBy` of [NUC 105](../../docs/nuc-0105.md), `chunk` of [NUC 184](../../docs/nuc-0184.md), `windows` of [NUC 192](../../docs/nuc-0192.md), the quantifier `all` of [NUC 62](../../docs/nuc-0062.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; three are suggested, not applied: report the cells of an input that two objects hold, compare a color that the rules give an object with its drawn cells, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 11 local runs of `agentic` on 27-Dec-2026 (UTC), ten of them exact matches, the scored run among them; the other one ended without a prediction |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input shows small pieces from left to right, with one blank
column between neighbors. Each piece has one color, except for a gray cell at
every end that faces another piece. The output closes the chain. The first piece
stays, and every other piece moves left and up or down until the two gray cells
that face each other lie side by side in one row. The gray cells take the color
of their piece.

`/arc-dataset` chose this puzzle by default, among the 348 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 33. No other available puzzle has as few.

## Gestalt overview

- **Whole grid.** Each input shows a chain that came apart, three pieces across
  a grid of three rows. Each output shows one closed chain, as wide as its
  pieces together.
- **Figures.** The pieces, each a small shape with one or two gray cells.
- **Relations.** The gray cells of two neighbors face each other across a gap,
  but in different rows.
- **Change.** The gaps close, and the gray cells disappear into their pieces.
  The gray cells decide the rows. Pieces pushed together in their own rows give
  none of the four training outputs, pieces with their top edges in line two,
  and pieces with their bottom edges in line three. Only the gray cells give all
  four.
- **World model.** One object for each piece, with its gray cells. The whole
  grid as one object fell short, because its pieces move by different distances.
  Nothing finer is needed, because a gray cell never leaves its piece.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one piece with its gray cells. It takes the standard entries without
`kind`, then two properties. `body_color` is the color of its other cells, and
`joints` lists the `[column, row]` places of its gray cells, counted from the
corner of the grid:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, body_color: int, joints: list):

$Object.kind is l9100 if all joint in $Object.joints: [$Object.x@first, $Object.x@first + $Object.width - 1].includes(joint[0]) and joint[1] >= $Object.y@first and joint[1] < $Object.y@first + $Object.height else unknown

if $Object.kind is not l9100 or $Object.joints.length < count link in Object.sortBy(piece => piece.x@first).windows(2): link.includes($Object):
    throw 'Object {{$Object.id}} must have a joint in its first or last column for each object beside it'

if $Object.kind is l9100:
    $Object.gaps is Object.flatMap(piece => piece.joints).sortBy(joint => joint[0]).chunk(2).filter(gap => $Object.x@first >= gap[1][0])
    $Object.x is $Object.x@first - $Object.gaps.sum(gap => gap[1][0] - gap[0][0] - 1)
    $Object.y is $Object.y@first - $Object.gaps.sum(gap => gap[1][1] - gap[0][1])
    $Object.color is $Object.body_color

if $Object.kind is l9100 and ($Object.width is 1 or $Object.height is 1):
    $Object.orientation is $Object.orientation@first % 180
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** An object whose joints all lie in the first or the last column of
  its box, and in one of its rows, is a piece, `l9100`, a single shape as in
  `746b3537`. Any other object is `unknown`.
- **Why the box counts.** The solver measures an object's box, but not its
  joints. Two pieces described as one have joints between those two columns, so
  they stay `unknown`.
- **Validation.** Every object must be a piece with a joint for each piece
  beside it. The place of a piece depends on all joints to its left, so one
  missing joint would misplace the rest of the chain. Leaving an unfit object
  undrawn instead would refuse 118 of the wrong descriptions below, not 538.
- **Transformation.** `gaps` takes the joints of all pieces from left to right,
  two by two. The outer ends of a chain have no joint, so each two face each
  other across a gap. A piece keeps the gaps to its left. It moves left by their
  blank columns, and up or down by the rows that their joints lie apart. Then
  the whole piece has one color, and a line loses its head, which was its gray
  end.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. In the
first row one thing is wrong with a grid's description. In the second each grid
is divided at random into objects, each described by its own cells:

| Descriptions | Number | Refused | Output right | Output wrong |
| --- | --- | --- | --- | --- |
| One thing wrong | 1,124 | 538 | 135 | 451 |
| Random divisions, 500 per grid | 2,000 | 1,999 | 0 | 1 |

Without the validation rule, 943 of the 1,124 descriptions and all 2,000
divisions would give a wrong output. Of the 451 wrong outputs the solver's
workbench refuses 262 by measuring the objects, and its checks on a training
pair notice 57 more. Nothing notices the other 132. Of these, 108 give a wrong
`body_color`, 12 leave it out, and 12 leave out `volume`, which changes no
drawing.

### Checks

The dataset brought one new form to the [dataset grammar](../arc.ebnf), a list
with a single item, `joints=[[1, 0]]`: `literal` now reads any number of further
items after the first, where it asked for at least one. A throwaway recognizer
derives all 805 programs of the 57 datasets from the grammar, and at least one
of them needs each alternative, optional part, and repetition of its syntax
rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 16
input states and all 16 output states come out again. So do the stored output
states of all 57 datasets, 588 of 588. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 53rd puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `8e5a5113`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 15:41 | 0 | 0, an exact match | 50.3s | 36 | 450,620 and 5,956 | $0.0098 |
| `further1` | 27-Dec-2026 15:42 | 1 | The agent went round in circles without submitting a prediction after 3 turns | 369.7s | 119, 57 refused | 3,447,186 and 41,438 | $0.0451 |
| `further2` | 27-Dec-2026 15:42 | 0 | 0, an exact match | 129.7s | 35, 4 refused | 777,648 and 16,404 | $0.0150 |
| `further3` | 27-Dec-2026 15:42 | 0 | 0, an exact match | 93.7s | 38, 9 refused | 654,460 and 9,280 | $0.0121 |
| `further4` | 27-Dec-2026 15:42 | 0 | 0, an exact match | 283.3s | 80, 18 refused | 1,643,630 and 27,124 | $0.0291 |
| `further5` | 27-Dec-2026 15:42 | 0 | 0, an exact match | 97.9s | 35, 2 refused | 454,544 and 5,747 | $0.0090 |
| `further6` | 27-Dec-2026 15:50 | 0 | 0, an exact match | 118.5s | 57, 10 refused | 767,337 and 15,014 | $0.0141 |
| `further7` | 27-Dec-2026 15:50 | 0 | 0, an exact match | 187.6s | 81, 31 refused | 1,988,496 and 28,554 | $0.0301 |
| `further8` | 27-Dec-2026 15:50 | 0 | 0, an exact match | 74.0s | 36, 3 refused | 798,166 and 7,460 | $0.0104 |
| `further9` | 27-Dec-2026 15:50 | 0 | 0, an exact match | 111.2s | 40, 3 refused | 652,473 and 12,272 | $0.0118 |
| `further10` | 27-Dec-2026 15:50 | 0 | 0, an exact match | 236.3s | 85, 33 refused | 2,069,221 and 36,569 | $0.0389 |

Each run was
`bun --no-env-file run agentic 234bbc79 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `6877ff68` (`nucleoid 1.0.0`), and no dataset changed
during them. The dataset grammar did not have its new form yet. The solver
offers its model every instruction dataset, this one with its annotated test
pair included, as the ARC instructions intend at this stage.

`run` is the scored run. The ten further runs were made in two batches of five,
`further1` to `further5` and then `further6` to `further10`, to see how rare the
failure of `further1` is. Each batch was fixed before its first run, and its
runs ran at the same time. In all eleven the agent read this dataset. In every
run it used this dataset's rules without a change. The solver started six of the
runs over, and five of those ended with an exact match.

In seven runs the first output that the agent drew for the middle piece of the
fourth training pair was wrong. That piece moves left and up. In the output it
touches a piece of the same color, so the grid does not show where one ends and
the other begins. After a refusal the agent often left out the cells that did
not match instead of moving the piece. No other training piece was drawn wrong
at first in more than two runs.

In `further1` and `further7` the agent drew the whole test input as the first
piece, beside the other three. It first stated that piece's own numbers. When
the workbench reported that they did not match the cells, it changed the
numbers, not the cells. The workbench then accepted the description, once in
`further1` and three times in `further7`, and the validation rule refused it
each time. `further7` was then started over and got it right. `further1` was
already in its third turn, after which the solver ended the run.

## Open items

- **Two objects can hold the same cells.** The workbench checks that an object's
  cells are those of its grid, and that every cell belongs to an object. Both
  held for the test input that `further1` and `further7` described as one piece
  beside three others.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, report
    the cells of an input that more than one object holds, as an open check
    beside `uncovered_cells`. No two objects of the 57 datasets share an input
    cell. In all runs of this command so far, 6 of the 565 accepted descriptions
    had such cells, in these two runs and one of `d23f8c26`.
- **No check compares the color that the rules give an object.** A wrong
  `body_color` goes unnoticed in a training pair.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `replay` and `misdrawn` compare a numeric color that the rules changed or
    added with the drawn cells, as the records of `d511f180` and `f76d97a5`
    suggest. Offline this notices all 108 wrong colors above, and all 96 such
    states in the 57 datasets match their cells.
- **A left-out argument goes unnoticed.** This holds for 24 of the descriptions
  above.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Twelve earlier records suggest the same change.
- **The rules allow some wrong joints.** They accept a joint in another row of
  its piece's box, or at the other end of the piece, 28 of the 103 wrong places
  above. The checks on a training pair notice all 28, but a test input has no
  output to compare with.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 57 datasets hold 69 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
