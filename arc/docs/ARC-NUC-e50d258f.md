# ARC-NUC-e50d258f -- The Rectangle With The Most Red Cells

Progress record for ARC training puzzle `e50d258f`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/e50d258f.json`](../data/training/e50d258f.json) |
| Instruction dataset | [`dataset.e50d258f.json`](../dataset/dataset.e50d258f.json): the puzzle's 3 original training pairs and its test pair, 11 instances, one per rectangle; one rule decides each object's kind by comparing the red cells of all rectangles; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; four are suggested, not applied: take a blank output matrix of any size for an object that leaves the output, compare the colors of a drawing also when the rules add a kind, and, as in earlier records, limit the examples the agent reads and report a test input for which nothing is drawn; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 2-Jan-2027 (UTC): the scored run and ten further runs, all exact matches |
| Updated | 2-Jan-2027 |

## Puzzle

Each of the three training inputs shows two or three full rectangles on an empty
ground of ten by ten cells. None touches another. Each is a mosaic in the same
three colors, cyan, blue and red, and no two rectangles look alike. The output
is one of them alone, cut out at its own size and otherwise unchanged. It is
always the one with the most red cells: three against two and one, five against
four and one, and three against two. Neither its size nor its place explains the
choice.

`/arc-dataset` chose this puzzle by default, among the 246 training puzzles that
were available. Its largest training matrix has the fewest cells, 100, and among
the puzzles of that size its training matrices together have the fewest, 353.

## Gestalt overview

- **Whole grid.** A few full rectangles in three colors lie apart on an empty
  ground. The output is one of them alone.
- **Figures.** Whole rectangles, each a mosaic of cyan cells with some blue and
  red ones.
- **Relations.** They differ in size, place and pattern, but only the number of
  red cells sets one apart in every pair.
- **Change.** One rectangle is cut out as it is, and the others vanish.
- **World model.** Each object is one whole rectangle, the figure seen first.
  The whole grid as one object falls short, because its box and its number of
  cells do not say which rectangle stays. Nothing finer is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and `red_count`, the number of red cells:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, red_count: int):

$Object.kind is l2163 if exactly 1 rectangle in Object: rectangle.red_count >= $Object.red_count else l1548

if $Object.volume@first is not $Object.width * $Object.height:
    throw 'Object {{$Object.id}} must be one whole rectangle'

$Object.x is 0

$Object.y is 0

if $Object.kind is not l2163:
    $Object.volume is 0
```

- **Kind.** `l2163` is the rectangle that stays, the only one that no other
  reaches in red cells. `l1548` is every other one.
- **Validation.** The cells of an object fill its box, because two rectangles
  described as one would add up their red cells.
- **Transformation.** The rectangle that stays moves to the top left corner, and
  the others keep no cell.

The [dataset's page](datasets/e50d258f.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,415 programs of the 156
datasets derive from it, and each of its 129 narrowings refuses at least one.

The number of red cells is the only plain count that picks the output in all
three training pairs. The largest share of red cells fits them as well, and so
does the surplus of red cells over blue ones, but each combines two counts.

The worker ran 124 descriptions of the training inputs, nearly all with one
thing wrong. Of these, 41 are refused, 60 give the right output, and 23 draw
nothing. None gives a wrong picture. Nothing measures `red_count`, so a count
that is off by one can cause a tie, after which nothing is drawn. On a training
pair that shows as a mismatch, and on the test input nothing shows it.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 2-Jan-2027 08:47 | 0 | 0, an exact match | 139.3s | 62, 1 refused | 1,818,186 and 8,938 | $0.0198 |
| `further1` | 2-Jan-2027 08:51 | 0 | 0, an exact match | 129.4s | 22, 2 refused | 604,743 and 7,928 | $0.0138 |
| `further2` | 2-Jan-2027 08:53 | 0 | 0, an exact match | 225.0s | 31, 2 refused | 774,743 and 7,351 | $0.0200 |
| `further3` | 2-Jan-2027 08:50 | 0 | 0, an exact match | 372.6s | 100, 8 refused | 3,440,774 and 20,977 | $0.0526 |
| `further4` | 2-Jan-2027 08:54 | 0 | 0, an exact match | 282.7s | 47, 10 refused | 1,007,466 and 21,282 | $0.0217 |
| `further5` | 2-Jan-2027 08:56 | 0 | 0, an exact match | 245.1s | 33, 8 refused | 885,167 and 18,381 | $0.0224 |
| `further6` | 2-Jan-2027 08:57 | 0 | 0, an exact match | 256.1s | 42, 11 refused | 1,219,358 and 23,729 | $0.0310 |
| `further7` | 2-Jan-2027 08:59 | 0 | 0, an exact match | 136.6s | 19, 2 refused | 536,929 and 10,374 | $0.0148 |
| `further8` | 2-Jan-2027 09:00 | 0 | 0, an exact match | 210.1s | 36, 10 refused | 781,748 and 19,227 | $0.0213 |
| `further9` | 2-Jan-2027 09:01 | 0 | 0, an exact match | 293.5s | 50, 16 refused | 1,276,927 and 30,990 | $0.0334 |
| `further10` | 2-Jan-2027 09:02 | 0 | 0, an exact match | 117.0s | 21, 1 refused | 449,201 and 6,893 | $0.0112 |

Each run was
`bun --no-env-file run agentic e50d258f --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `cf565c05` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
All eleven are exact matches: four in the first turn, five in the second, and
`further3` and `further9` in their third.

Nine turns were lost on the way, five of them at the first training pair. There
the agent gave a rectangle that leaves the output a blank output matrix, but in
the size of the rectangle instead of the output's, and sent it again. That was
the only finding in 50 of the 69 refused descriptions, in every run but the
scored one. Of the 45 next tries, 36 sent the same matrices, and 9 were right.

The other four lost turns ended with the same page of the grammar read again
(`further2`), 47 calls of `examples` (`further3`), a misplaced cell in the test
description (`further4`), and all three rectangles typed into one matrix
(`further6`).

## Open items

- **Blank output matrices.** Suggested, not applied: in
  `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` take a training
  object that leaves the output without an `output_instance_matrix`, or with a
  blank one of any size. Today the matrix must have the size of the output grid
  although it holds nothing. That was the only finding in 50 of the 69 refused
  descriptions, and it cost five of the nine lost turns.
- **Colors of a drawing.** Suggested by the worker, not applied: in
  `arc/agentic/src/workbench/findings.ts`, let `misdrawn` leave `kind` out when
  it compares an object's input state with its output state. The rules decide
  the kind, so the two never agree, and the workbench then compares only the
  outline. Offline, a drawing with one cell in a wrong color passed on a
  training pair of this puzzle, of `be94b721` and of `48d8fb45`. The
  [record of `68b16354`](ARC-NUC-68b16354.md#runs) already describes the gap.
  All drawings of the test input were right here.
- **Examples without end.** Suggested, not applied, as in the
  [record of `bd4472b8`](ARC-NUC-bd4472b8.md#open-items): in
  `arc/agentic/src/workbench/tools/study.ts`, refuse further unrelated examples
  after a set number. The scored run read 46 of them, and `further3` lost a turn
  with 47 calls.
- **An empty prediction.** Suggested by the worker, not applied, as in the
  [record of `72ca375d`](ARC-NUC-72ca375d.md#open-items): in
  `arc/agentic/src/workbench/tools/composition.ts`, report a test input for
  which nothing is drawn. A miscounted tie would end so. No prediction here was
  empty.
- **A tie.** No pair shows two rectangles with the most red cells, and the rules
  then draw nothing.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw` statement. Written bare, the statement raises only `class Object`
  instead of its text. The 156 datasets hold 145 quotes in all, and none has a
  bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
