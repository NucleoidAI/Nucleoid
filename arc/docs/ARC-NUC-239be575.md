# ARC-NUC-239be575 -- Linked or Separate Squares

Progress record for ARC training puzzle `239be575`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/239be575.json`](../data/training/239be575.json) |
| Instruction dataset | [`dataset.239be575.json`](../dataset/dataset.239be575.json): the puzzle's 6 original training pairs and its 2 test pairs, 43 figure instances, 29 of them in the training pairs; one rule decides the object's kind from the number of squares it holds; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes, so no quote-free NUC was started |
| Solver changes | None applied; four are suggested, not applied: name the division setting of an example, list the needed step first once the tries are used up, compare a drawing with its `fill_color`, and turn a practice grid as a whole |
| Solver runs | 11 local runs of `agentic` on 29-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 29-Dec-2026 |

## Puzzle

Each training input shows two 2 by 2 squares of color 2 among scattered cells of
color 8, on a grid of 5 or 6 rows and 5 to 7 columns. The output is a single
cell. It has color 8 when cells of color 8 lead from one square to the other,
and it is empty when they do not. Three of the six training outputs are empty.

`/arc-dataset` chose this puzzle by default, among the 328 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 42, and it has the fewest cells in total
among the available puzzles with that count, 228.

## Gestalt overview

- **Whole grid.** An input is a small field of scattered cells with two solid
  squares in it. An output is one cell, the answer to one question about the
  whole input.
- **Figures.** The two squares stand out first. The other cells group into
  trails and loose cells. Where a trail runs from one square to the other, the
  three form one large figure.
- **Relations.** Only one matters: whether the two squares hang together.
- **Change.** The linked figure becomes the one cell, and everything else
  vanishes. Without a link nothing is left.
- **World model.** One object per figure, which is everything that hangs
  together edge to edge, whatever its colors. That is the level seen first, so
  nothing finer is needed.

## Dataset

The dataset holds the six original training pairs in source order, followed at
the same level by the puzzle's two test pairs, which the same rules annotate. To
the standard entries without `kind`, the class adds `square_count`, the number
of squares that the figure holds:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, square_count: int):

$Object.kind is l7146 if $Object.square_count is 2 else l1548

if $Object.volume@first < $Object.width@first + $Object.height@first + $Object.square_count - 1:
    throw 'Figure {{$Object.id}} has too few cells for one piece, joined edge to edge, with square_count {{$Object.square_count}}'

if $Object.kind is l7146:
    $Object.fill_color is 8
    $Object.x is 0
    $Object.y is 0
    $Object.width is 1
    $Object.height is 1
    $Object.volume is 1
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** A figure that holds both squares is `l7146`, any other `l1548`. The
  two cover every object, so none is `unknown`.
- **Transformation.** The linked figure becomes one cell of color 8. Any other
  figure leaves no cell.
- **Validation rule.** The link lies in how a grid is divided into figures, not
  in the rules. So this rule asks whether an object can be one piece at all. A
  piece that is joined edge to edge has at least width plus height less one
  cells, and one more for each full square in it.
- **Empty outputs.** This is the first dataset whose training outputs include an
  empty grid. The solver needs no change for it: it crops the empty canvas and
  the expected `0` to nothing, and their difference is 0.
- **Quotes.** The message of the validation rule is the only one. Its bare
  spelling raises a `SyntaxError`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

- **Edges only, or corners too.** Figures whose cells may also join at a corner
  give the same outputs in every pair. The dataset joins edges, because each of
  the three linked training pairs has a link that needs no corner. The evidence
  is weak.
- **Chance measures.** Of 40 simple measures of an input that the worker tried,
  four also separate the training outputs, such as whether the number of empty
  cells is even. None of them says what the squares are for.

### What the worker compared

| Objects | In the training pairs | Why not taken |
| --- | --- | --- |
| Whole figures | 29 | taken: the link is one short statement |
| The two squares, and trails of one color | 50 | needs a list of cells for each trail and a long condition for contact |
| The two squares, and single cells linked by a transitive path | 75 | goes down to cells, and the solver cannot read the states, because the links form a circle |

### What the rules refuse

| What the worker ran on the training pairs | All | Refused | Right | Cell missing | Wrong cell |
| --- | --- | --- | --- | --- | --- |
| Descriptions with one thing wrong | 500 | 100 | 394 | 6 | 0 |
| Every miscount of one figure's squares, 0 to 3 | 87 | 70 | 6 | 9 | 2 |
| Other divisions into objects | 500 | 443 | 36 | 14 | 7 |

The whole grid as one object still passes, because it has cells enough. So do
pieces of one color, which never hold both squares.

### Checks

The [dataset grammar](../arc.ebnf) gained one form: a message may now end with a
placeholder, so the text after the last one is optional. A throwaway recognizer
derives all 1,098 programs of the 77 datasets from the grammar, and at least one
of them needs each alternative, optional part, and repetition of its syntax
rules. The grammar changed only after the last run, because the solver's agent
can read it.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, and every
pair's masks merge to its input and to its output without overlap. All 43 input
states and all 43 output states come out again, and so do the stored input and
output states of all 77 datasets, 807 of 807 each. A second script read the six
training pairs anew and came to the same transformation. No hint was given.

Two things about how the dataset came about are on record here:

- **The validation rule is newer than the rest.** The worker fixed the kinds,
  the transformation, and the division before it read the test pairs. Afterwards
  it replaced the validation rule, because the first one refused none of the 500
  divisions above. No test pair can have shaped the new rule, since its bound is
  true of every figure that is joined edge to edge. The caller confirmed it on
  all 100,060 such figures in a box of 5 by 4 cells.
- **Outside knowledge.** The worker recalled that a public solver for this
  puzzle joins cells at corners too. It said so and chose edges all the same.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 73rd puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `e179c5f4`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 29-Dec-2026 02:08 | 0 | 0, an exact match | 137.3s | 34, 3 refused | 785,869 and 11,416 | $0.0176 |
| `further1` | 29-Dec-2026 02:10 | 0 | 0, an exact match | 210.5s | 28 | 460,779 and 8,194 | $0.0137 |
| `further2` | 29-Dec-2026 02:10 | 0 | 0, an exact match | 229.0s | 30, 1 refused | 623,085 and 10,062 | $0.0167 |
| `further3` | 29-Dec-2026 02:14 | 0 | 0, an exact match | 219.4s | 33, 2 refused | 741,824 and 10,263 | $0.0179 |
| `further4` | 29-Dec-2026 02:14 | 0 | 0, an exact match | 192.9s | 28, 1 refused | 566,731 and 9,844 | $0.0161 |
| `further5` | 29-Dec-2026 02:17 | 0 | 0, an exact match | 186.2s | 38, 4 refused | 1,093,115 and 10,096 | $0.0140 |
| `further6` | 29-Dec-2026 02:17 | 0 | 0, an exact match | 328.6s | 81, 34 refused | 3,675,542 and 19,952 | $0.0352 |
| `further7` | 29-Dec-2026 02:20 | 0 | 0, an exact match | 190.5s | 37, 1 refused | 779,521 and 12,134 | $0.0193 |
| `further8` | 29-Dec-2026 02:23 | 0 | 0, an exact match | 145.8s | 25 | 476,639 and 8,100 | $0.0143 |
| `further9` | 29-Dec-2026 02:23 | 0 | 0, an exact match | 237.4s | 38, 6 refused | 1,087,280 and 14,205 | $0.0193 |
| `further10` | 29-Dec-2026 02:25 | 0 | 0, an exact match | 180.4s | 27, 1 refused | 748,720 and 11,472 | $0.0181 |

Each run was
`bun --no-env-file run agentic 239be575 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `a5f2c48d` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pairs included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

Every run read this dataset first and began with its rules, apart from the names
of the kinds, which the solver changes in its examples. All 79 practice copies
were drawn right.

The runs did not all divide the test input as the dataset does. They pass all
the same, since no division here changes whether one object holds both squares:

| Division of the test input in the end | Runs |
| --- | --- |
| Every object joined edge to edge, as in the dataset | 5 |
| One or two objects joined at a corner | 5 |
| One object in separate pieces | 1 |

In four of these runs the validation rule refused the division, eight times in
all. The scored run then divided the input anew. The other three deleted the
rule and kept their division. One of them, `further6`, first tried the refused
rules seven more times, which explains its 81 calls.

## Open items

- **The agent does not learn how an example was divided.** Its tool `components`
  joins corners unless told otherwise, and 62 of its 70 calls did so. Only
  joining edges gives the figures of this dataset.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/study.ts`, let
    `examples` name the settings of `components` that give an example's own
    objects in every training pair. There is at least one for 45 of the 73
    datasets with a puzzle file.
- **The needed step comes second.** Once the tries for the test are used up,
  only new rules help. The list of remaining steps still puts the optional
  practice pairs first, and `further6` worked through all of them before it
  changed its rules. This is the only run that shows it.
  - Suggested, not applied: in `arc/agentic/src/workbench/loop.ts`, let
    `remaining` leave out optional practice until new rules are defined.
- **A drawing in the wrong color can pass**, although the state names its
  `fill_color`.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` compare the two. In the training pairs, all 126 objects of 17
    datasets that have a `fill_color` and draw cells have that color. In the
    runs so far, it would have refused one practice drawing, of `ce4f8723`.
- **A practice picture can contradict its own output.** The solver turns each
  object about its own box, so separate figures can come to touch, and linked
  ones can part. That happens in three of the six training pairs. It did no harm
  here, since each copy is judged on its own.
  - Suggested, not applied: in `arc/agentic/src/domain/synthesis.ts`, turn the
    grid as a whole.
- **Edges or corners** stays open, as said above.
- **Quote-free spellings.** The 77 datasets hold 76 quotes, one of them in this
  dataset, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
