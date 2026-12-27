# ARC-NUC-4c4377d9 -- Block Under Its Mirror Image

Progress record for ARC training puzzle `4c4377d9`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/4c4377d9.json`](../data/training/4c4377d9.json) |
| Instruction dataset | [`dataset.4c4377d9.json`](../dataset/dataset.4c4377d9.json): the puzzle's 4 original training pairs and its test pair, 5 block instances, one per pair; the rules decide each object's kind from its properties; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md). For the datasets' quotes, the round prepared the quote-free [NUC 279](../../docs/nuc-0279.md): Rejected, because an accepted program that is typed into the line REPL changed its output, so the quotes stay |
| Solver changes | None applied; two are suggested, not applied: refuse an implementation that leaves out a constructor argument, and compare where the original block sits in a drawing with the training outputs |
| Solver runs | 6 local runs of `agentic` on 26-Dec-2026, all exact matches: the scored run and five further runs |
| Updated | 26-Dec-2026 |

## Puzzle

Every training input is a 3 by 4 block, 3 rows of 4 columns, of two colors and
without a zero cell. The output has 6 rows: the top-bottom mirror image of the
block, with the unchanged block below it. The colors differ from pair to pair:
9 and 5, 4 and 1, 9 and 4, 3 and 5.

`/arc-dataset` chose this puzzle by default, among the 366 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 24, and its training matrices hold 144
cells in all.

## Gestalt overview

- **Whole grid.** Each input is one solid block that fills its canvas. Each
  output is a block of the same width and twice the height that reads the same
  from the bottom up as from the top down.
- **Figures.** One figure per grid: the whole block, with the two colors as its
  pattern.
- **Relations.** The output is the block and its mirror image, touching along
  the block's top edge, which is the mirror line.
- **Change.** The block stays as it is, and its mirror image grows out of its
  top edge. No color changes.
- **World model.** One object per grid, the whole block, which is the figure
  seen first. No finer model is needed: a color region, a row, or a cell alone
  says nothing about where its mirror image lies.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. Every
object takes the standard entries without `kind`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if $Object.volume@first is $Object.width * $Object.height@first else unknown

if $Object.kind is l9100 and Object.length > 1:
    throw 'Block {{$Object.id}} must be the only object on its canvas'

if $Object.kind is l9100:
    $Object.mirror_direction is up
    $Object.height is $Object.height@first * 2
    $Object.volume is $Object.volume@first * 2

if $Object.kind is not l9100:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
applies to that kind, and only then does the kind transform the object.

- **Kind.** A block fills its box, so its volume is its width times its height.
  The solver measures all three numbers, and a single wrong one leaves the
  object `unknown`.
- **Validation.** A block is the only object on its canvas. Its top edge is the
  mirror line of the grid only then.
- **Transformation.** The block doubles its height and its volume.
  `mirror_direction` says on which side the mirror image lies. Without it, the
  output state would equal that of `dataset.6fa7a44f.json`, whose mirror image
  lies below the block, because `x` and `y` stay 0 in both.
- **Any other object** has no cell in the output, so it is not drawn. The last
  rule asks for `is not l9100`, since a left-out volume, width, or height gives
  the kind `null` and not `unknown`.

Of the 16 ways to stack two copies of a block, each as it is, mirrored, or
turned by half, only this one fits all four training pairs. The fourth pair
alone also fits the left-right mirror image. The
[README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker tried wrong descriptions of the training pairs on the rules alone:

| Result | Descriptions |
| --- | --- |
| Refused | The rows, columns, cells, or halves of a grid; the block described twice; all 3,163 ways to cut the grid into two or more rectangles; 542 of 1,000 random cuts into sets of cells |
| Not refused, nothing drawn | The two color regions; a single wrong or missing volume, width, or height; the other 458 random cuts |
| Accepted, output right | A wrong or missing orientation |
| Accepted, output wrong | A rectangular part of the block alone; width and height swapped; a wrong or missing `x` or `y` |

The solver's workbench measures the objects itself. It caught the wrong
descriptions of the last row that the worker tried in it, except a missing `y`
on a training pair.

### Checks

The [dataset grammar](../arc.ebnf) already derived every form that the dataset
uses, so it did not change. A throwaway recognizer derived all 504 programs of
the 39 datasets from it, and at least one of them needs each alternative,
optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script
of its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 5
input states and all 5 output states come out again. So do the stored output
states of all 39 datasets, 373 of 373. No hint was given.

The worker wrote the dataset and its README paragraph and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 35th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `b1948b0a`. No workflow was
dispatched.

## Quote-free NUC

After the run, the invocation listed every quote in the code fields of
`arc/dataset/` and tried each bare spelling on the accepted runtime at
`78de1281`. The 39 datasets hold 54, one of them in this dataset, and no
accepted program could write any of them without quotes:

| Quotes | Where | Bare spelling | Result |
| --- | --- | --- | --- |
| 35 | the default of a class parameter, `kind: str = 'default'` | `kind: str = default` | `SyntaxError: Expected a scalar literal parameter default` |
| 19 | the message of a validation rule | its words right after `throw` | 8 throw the class `Object` instead of the message; 7 are syntax errors at a word such as `of`; 4 raise a `ReferenceError`, in this dataset `Block is not defined` |

No earlier NUC proposed either spelling. The invocation therefore prepared
[NUC 279](../../docs/nuc-0279.md), *Quote-Free Defaults and Messages*, for all
of them, as a single proposal. A parameter takes a word as its default after
`is`, and a `throw` takes the rest of its line as its message after a colon:

```nuc
class Ticket(price: int, status: str is open):
    this.price = price
    this.status = status

if $Ticket.price > 100:
    throw: Ticket {{$Ticket.id}} costs more than 100
```

Both are syntax errors at the accepted revision, and the one break that the user
accepts for bare words was not needed.

The user authorized a new, empty strategy policy on 26-Dec-2026, and its
selector chose `reuse_first`, the first arm of a cold start. The learner updated
the policy with the trial's reward, which is -1 because an independent check
failed.

NUC 279 is **Rejected** (`77f2eadd`). Its candidate compiles and passes every
test, but it is not backward compatible. The line REPL reads each typed line on
its own. When a line ends in the dot of a member and the next one starts with
`throw :`, the candidate reads that line as a message, so an accepted program
that is typed line by line prints another result. In a file, which is how the
solver runs its programs, the same program is unchanged. Nothing of the
candidate is integrated.

The NUC never ran against the puzzle, and the datasets keep their quotes. The
caller had tried the bare spellings offline on the candidate: 5,304 worlds of
the 39 datasets came out the same in both spellings.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 26-Dec-2026 16:40 | 0 | 0, an exact match | 35.4s | 17 | 148,714 and 2,481 | $0.0041 |
| `further1` | 26-Dec-2026 16:42 | 0 | 0, an exact match | 35.7s | 21 | 175,225 and 2,054 | $0.0042 |
| `further2` | 26-Dec-2026 16:42 | 0 | 0, an exact match | 35.5s | 20 | 174,680 and 2,080 | $0.0030 |
| `further3` | 26-Dec-2026 16:42 | 0 | 0, an exact match | 36.7s | 21 | 180,463 and 2,375 | $0.0038 |
| `further4` | 26-Dec-2026 16:42 | 0 | 0, an exact match | 36.2s | 17 | 159,472 and 2,357 | $0.0036 |
| `further5` | 26-Dec-2026 16:42 | 0 | 0, an exact match | 42.7s | 22, 2 refused | 279,295 and 4,248 | $0.0048 |

Each run was
`bun --no-env-file run agentic 4c4377d9 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `78de1281` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset
and used its form: the rules decided the kind, and no implementation named one.
It also read `dataset.6fa7a44f.json` or `dataset.8be77c9e.json`.

The runs say little about the direction of the mirror image. The test block is
its own top-bottom mirror image, so a drawing with the block set twice matches
as well.

## Open items

- **No check reads `mirror_direction`.** Offline, the workbench accepted
  drawings of a training pair with every mirror image on the wrong side of its
  block.
  - Suggested, not applied: compare where the original block sits in a
    synthesized output with where it sits in the training outputs, in the
    checks of `arc/agentic/src/workbench/`.
- **A left-out argument goes unnoticed.** Nucleoid gives a missing constructor
  argument the value `null`. For a training pair the workbench did not notice a
  missing `y`.
  - Suggested, not applied, as for `b1948b0a`: in
    `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` refuse an
    implementation that leaves out an argument of the class declaration.
- **A rectangular part of the block passes the rules.** No rule can know what
  a description leaves out. The workbench reports the cells that no object
  covers.
- **One quote is left in this dataset,** around the message of its validation
  rule, and 53 in the others. Neither kind has an accepted bare spelling.
  [NUC 279](../../docs/nuc-0279.md) proposed both and is Rejected, for the break
  described above. A later revision needs a proposal and an evaluation of its
  own.
