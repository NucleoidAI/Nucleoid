# ARC-NUC-662c240a -- The Tile without Diagonal Symmetry

Progress record for ARC training puzzle `662c240a`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/662c240a.json`](../data/training/662c240a.json) |
| Instruction dataset | [`dataset.662c240a.json`](../dataset/dataset.662c240a.json): the puzzle's 4 original training pairs and its test pair, 15 instances, three per pair; one rule decides each tile's kind from the places of its rarer color; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the counting quantifiers of [NUC 176](../../docs/nuc-0176.md), the quantifier `all` of [NUC 62](../../docs/nuc-0062.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two are suggested, not applied: compare the points of an object with its cells, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a 9 by 3 grid, a stack of three square tiles. Each tile
is filled with two colors of its own. Two of the tiles are their own mirror
images over the diagonal from the top left to the bottom right. The output is
the third tile, unchanged.

`/arc-dataset` chose this puzzle by default, among the 356 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 27, and no other available puzzle ties
with it. All its training matrices together have 144.

## Gestalt overview

- **Whole grid.** Each input is a stack of three filled square tiles. Each
  output is one of these tiles.
- **Figures.** The three tiles, each with a pattern of two colors.
- **Relations.** Two tiles are symmetric over their main diagonal, and one is
  not. The odd tile has no fixed place in the stack.
- **Change.** The odd tile stays and becomes the whole output. The other two
  disappear.
- **World model.** One object per tile, the figures seen first. Tiles described
  only by measured numbers fell short, because all of them have the same box,
  the same number of cells and the same orientation. Each tile therefore also
  lists the places of its rarer color, but it stays one object. No cell became
  an object of its own.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one tile of the stack. It takes the standard entries without `kind`,
and `points`, the places of the cells in the tile's rarer color, each written as
`[column, row]` and counted from the tile's top-left corner:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, points: list):

$Object.kind is unknown if $Object.width is not $Object.height or $Object.volume@first is not $Object.width * $Object.height else l3075 if all point in $Object.points: $Object.points.includes([point[1], point[0]]) else l1360

if Object.sum(tile => tile.volume@first) is canvas_width * canvas_height and not exactly 1 tile in Object: tile.kind is l1360:
    throw 'Object {{$Object.id}} must belong to a stack in which exactly one tile differs from its diagonal mirror image'

if $Object.kind is l1360:
    $Object.x is 0
    $Object.y is 0

if $Object.kind is not l1360:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** `l3075` is a filled square that is its own mirror image over the
  main diagonal, and `l1360` one that is not. Both kinds are new, because no
  other dataset names a figure by its symmetry. An object that is not a filled
  square stays `unknown`, since only a square lands on itself when it is
  mirrored over its diagonal.
- **Why the points decide.** The mirror image of the place `[column, row]` is
  `[row, column]`, so in a symmetric tile every point has its partner among the
  points. The training pairs would also fit a symmetry over either diagonal, or
  over any axis. The main diagonal is the one axis that all eight other training
  tiles share, so the rule asks for no other.
- **Transformation.** The odd tile moves to the top-left corner of the output.
  An object of any other kind gives up its cells and is not drawn.
- **Validation.** A complete stack must have exactly one odd tile. Two would be
  drawn over each other, and without one the output would be empty. The rule
  waits until the tiles fill the canvas, so it refuses neither an unfinished
  stack nor the solver's synthesized copies, which do not fill their larger
  canvas.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. The first
row has one thing wrong with a grid's description. The second divides each grid
at random into objects, each described by its own cells:

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 1,094 | 294 | 730 | 62 | 8 |
| Random divisions, 500 per grid | 2,000 | 2,000 | 0 | 0 | 0 |

Without the validation rule, 79 of the 1,094 descriptions would draw a wrong
tile. A kind rule that asked only for a square box, not for a filled one, would
draw a wrong picture in 295 of the 2,000 divisions. The 8 wrong outputs come
from an odd tile and another one that have each other's points. The solver's
workbench keeps a check open for these on a training pair. It refuses 54 of the
62 empty outputs by measuring the tiles, and it keeps a check open for the other
8.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 677 programs of the 49
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 15
input states and all 15 output states come out again. So do the stored output
states of all 49 datasets, 496 of 496. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 45th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `d4469b4b`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 10:08 | 0 | 0, an exact match | 56.9s | 19 | 307,240 and 3,882 | $0.0055 |
| `further1` | 27-Dec-2026 10:09 | 0 | 0, an exact match | 77.8s | 23 | 280,371 and 3,874 | $0.0062 |
| `further2` | 27-Dec-2026 10:09 | 0 | 0, an exact match | 75.7s | 21, 1 refused | 317,065 and 3,977 | $0.0046 |
| `further3` | 27-Dec-2026 10:09 | 0 | 0, an exact match | 59.1s | 18 | 283,830 and 3,791 | $0.0039 |
| `further4` | 27-Dec-2026 10:09 | 0 | 0, an exact match | 69.5s | 20 | 314,969 and 6,678 | $0.0054 |
| `further5` | 27-Dec-2026 10:09 | 0 | 0, an exact match | 75.2s | 18 | 285,131 and 3,824 | $0.0047 |

Each run was
`bun --no-env-file run agentic 662c240a --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `a2e17cde` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
It used this dataset's rules without a change.

## Open items

- **Traded points go unnoticed on the test input.** The workbench compares the
  numbers of an object with its cells, but not its `points`. Offline, each
  training pair in turn stood in for the test input, and the odd tile and
  another one got each other's points. In all eight cases the workbench raised
  no check, and the wrong tile was submitted.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, compare
    the `points` of an object with its cells. They must be the places of all its
    cells or of those in one color, counted from its own corner or from the
    corner of the canvas. This holds for all 35 objects of the three datasets
    that have `points`, and it would have refused all eight cases.
- **A left-out argument goes unnoticed on the test input.** The workbench
  accepts an odd tile without its volume. The rules then leave it `unknown` and
  draw nothing, and the agent can submit the empty output.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Nine earlier records suggest the same change.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 49 datasets hold 63 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
