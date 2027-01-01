# ARC-NUC-3eda0437 -- The Largest Gap Filled

Progress record for ARC training puzzle `3eda0437`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/3eda0437.json`](../data/training/3eda0437.json) |
| Instruction dataset | [`dataset.3eda0437.json`](../dataset/dataset.3eda0437.json): the puzzle's 4 original training pairs and its test pair, 5 instances, one per pair, the whole figure of each grid; one rule decides the kind from the figure's points; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC), all exact matches: the scored run and ten further runs |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input is a low and wide grid, two to four rows high and 20 or 30
columns wide, strewn with cells of color 1, in one pair with two of color 5
among them. Empty cells are left between them. In the output the largest empty
rectangle of at least two rows is filled with color 6, and every other cell
stays as it is. In each pair exactly one rectangle is the largest. In the first
pair a single empty row of ten cells is larger than the filled rectangle of
eight, so a row alone does not count.

`/arc-dataset` chose this puzzle by default, among the 258 training puzzles that
were available. Its largest training matrix has the fewest cells, 90, and among
the puzzles of that size its training matrices together have the fewest, 580.

## Gestalt overview

- **Whole grid.** A low strip strewn with cells, like a worn wall with holes in
  it. In the output its largest hole is filled.
- **Figures.** All colored cells of a grid are seen together, as one pattern
  that reaches every edge. The gaps in it come second.
- **Relations.** A gap is what the figure leaves free. Gaps are compared by
  their area, and one is the largest.
- **Change.** The largest rectangular gap gets color 6. The figure itself stays
  as it is.
- **World model.** The object is the whole figure. A gap has no cell in the
  input that could be described, so the rules find it from the places of the
  figure's cells. No finer object is needed.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and the list of the figure's points:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, points: list):

$Object.kind is l9100 if (count point in $Object.points: point[0] in $Object.x..<$Object.x + $Object.width and point[1] in $Object.y..<$Object.y + $Object.height) is $Object.volume@first else unknown

if $Object.kind is not l9100 or Object.length > 1:
    throw 'Object {{$Object.id}} must be the only object on its canvas and have one point per cell, each inside its box'

if $Object.kind is l9100:
    $Object.gap is (those x in $Object.x..<$Object.x + $Object.width, y in $Object.y..<$Object.y + $Object.height, width in 2..=$Object.x + $Object.width - x, height in 2..=$Object.y + $Object.height - y: none point in $Object.points: point[0] in x..<x + width and point[1] in y..<y + height).maxBy(gap => gap.width * gap.height)
    $Object.gap_color is 6
    $Object.volume is $Object.volume@first + $Object.gap.width * $Object.gap.height
```

- **Kind.** `l9100` is a whole figure. As many of its points have to lie in its
  box as the solver counts cells, which ties the list to the measured numbers.
- **Validation.** An object without that kind is refused, and so is one that is
  not alone on its canvas.
- **Transformation.** Of all boxes at least two wide and two high that hold no
  point, `gap` is the one with the largest area. It is filled with `gap_color`,
  and `volume` grows by its area.

The [dataset's page](datasets/3eda0437.md) describes it in full.

The [dataset grammar](../arc.ebnf) gained one form: a description such as
`those x in a, y in b, width in c, height in d: condition` may now run through
more than two ranges. All 2,215 programs of the 146 datasets derive from it, and
each of its 129 narrowings refuses at least one.

The worker also ran wrong descriptions of the training inputs. Of 77 general
ones, 59 are refused and the other 18 still give the right output. Lists with
the row before the column, and lists read off the crop of a turned copy, are
always refused. On 59 random figures the rule for the gap agrees with an
independent search.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 23:10 | 0 | 0, an exact match | 134.8s | 30, 7 refused | 811,318 and 7,297 | $0.0079 |
| `further1` | 1-Jan-2027 23:12 | 0 | 0, an exact match | 123.9s | 26, 7 refused | 747,756 and 8,098 | $0.0108 |
| `further2` | 1-Jan-2027 23:13 | 0 | 0, an exact match | 206.5s | 31, 11 refused | 1,015,882 and 16,760 | $0.0188 |
| `further3` | 1-Jan-2027 23:18 | 0 | 0, an exact match | 199.4s | 29, 6 refused | 771,829 and 8,748 | $0.0104 |
| `further4` | 1-Jan-2027 23:23 | 0 | 0, an exact match | 150.1s | 36, 7 refused | 1,040,785 and 7,909 | $0.0128 |
| `further5` | 1-Jan-2027 23:26 | 0 | 0, an exact match | 170.2s | 25, 5 refused | 868,162 and 6,411 | $0.0117 |
| `further6` | 1-Jan-2027 23:30 | 0 | 0, an exact match | 137.4s | 26, 7 refused | 991,372 and 8,695 | $0.0099 |
| `further7` | 1-Jan-2027 23:33 | 0 | 0, an exact match | 144.5s | 36, 7 refused | 1,082,890 and 8,502 | $0.0100 |
| `further8` | 1-Jan-2027 23:36 | 0 | 0, an exact match | 230.0s | 46, 6 refused | 1,237,670 and 8,089 | $0.0126 |
| `further9` | 1-Jan-2027 23:37 | 0 | 0, an exact match | 168.2s | 28, 7 refused | 741,763 and 8,400 | $0.0082 |
| `further10` | 1-Jan-2027 23:41 | 0 | 0, an exact match | 115.8s | 29, 8 refused | 826,516 and 7,493 | $0.0082 |

Each run was
`bun --no-env-file run agentic 3eda0437 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `487beb67` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
All eleven are exact matches, ten of them in the first turn and `further8` in
the second. In each, the first description of the test input was right, with a
list of points that fits its cells. Practice was harder, because each copy is
turned and its list of up to 45 points has to be written anew: 40 of 44
descriptions of practice copies were refused, most of them by the validation
rule, and no drawing of a copy was accepted.

## Open items

- **A column that drifts by one.** When the column numbers of one row are off by
  one, the count of the points still fits. In 6 of 12 such descriptions of the
  training inputs the rules then found a wrong gap. A training pair shows it, a
  test input does not.
- **What the pairs leave open.** A single row of ten empty cells stays empty in
  the first pair, so a gap has at least two rows. That it also has at least two
  columns is a reading by symmetry. Of two equally large gaps the rules take the
  leftmost. No pair shows a figure with two largest gaps, or with none.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw`. Its bare spelling is a `SyntaxError`, because of the comma in it, and
  without the comma it throws `class Object` instead of its text. The 146
  datasets hold 131 quotes in all, and none has a bare spelling with the same
  value. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
