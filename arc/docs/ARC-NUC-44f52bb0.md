# ARC-NUC-44f52bb0 -- Mirror Symmetry Check

Progress record for ARC training puzzle `44f52bb0`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/44f52bb0.json`](../data/training/44f52bb0.json) |
| Instruction dataset | [`dataset.44f52bb0.json`](../dataset/dataset.44f52bb0.json): the puzzle's 6 original training pairs and its 2 test pairs, one whole-pattern instance each (8 instances); version 4, which reads the canvas width from the solver's `canvas_width`, committed in `f771c15` and moved to the standard entries in `521aa3c`, replacing version 3, which derives `symmetric` by a rule and which `6d3acec` committed, version 2's input `symmetric`, and version 1's 32 point instances; orientation labelled by shape and the shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; since 27-Nov-2026 no rule changes `kind`, so every output keeps its input kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested for any version, so no proposal strategy was selected; the `symmetric` rule of versions 3 and 4 uses the quantifiers of [NUC 62](../../docs/nuc-0062.md) and the deep-equality `includes` of [NUC 61](../../docs/nuc-0061.md) |
| Solver changes | On 4-Nov-2026, at the user's request, every `nucleoid.run` call in `src/analyzer.ts` and `src/visualizer.ts` declares `canvas_width` and `canvas_height` at the start of its program; one suggested change awaits review, not applied; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 3 local runs on 4-Nov-2026: version 1 exit 1 before any model call (`OPENROUTER_API_KEY is required`); version 2 exit 0; version 3 exit 0; version 4 not run; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a 3 by 3 canvas holding one pattern of color-2 cells,
and each output is a single 1 by 1 cell. The cell is color 1 when the pattern
is left-right mirror symmetric, every cell having a cell of its color in the
same row at the mirrored column, and color 7 otherwise. Three of the six
training inputs are symmetric. The number of cells does not decide the
output, and two inputs that are symmetric only in another sense, a Z that is
a half turn of its own shape and an L that mirrors itself across its own
diagonal, give 7. The training pairs do not separate a flip across the
canvas's center line from a flip across the pattern's own box, because every
symmetric training pattern spans the canvas width. Across the canvas, they do
not separate the left-right mirror from a top-bottom mirror or a half turn
either. The output canvas shrinks from 3 by 3 to 1 by 1, so the dataset is
`FIT`.

## Gestalt overview

- **Whole grid.** A 3 by 3 background canvas holds one pattern of color-2
  cells; the output is one cell.
- **Figures.** One figure per grid, the whole pattern, whether or not its
  cells touch.
- **Relations.** The pattern is held against its mirror image across the
  canvas's vertical center line, and three of the six training patterns
  match it.
- **Change.** The whole pattern collapses into one cell: color 1 when it is
  mirror symmetric, color 7 when it is not.
- **World model.** One object per pair, the whole pattern. Its `points` list
  is data that the symmetry rule quantifies over, not separate objects.
  Version 1's one point per cell was finer than the figure, and the user's
  hint for version 2 moved the model to the whole pattern.

## Dataset

The dataset holds the six original training pairs in source order, followed
at the same level by the puzzle's two test pairs, which the same rules
annotate. Every input mask keeps the full 3 by 3 canvas with zero padding,
and every output mask is the complete 1 by 1 output. Each pair has one
instance of `Obj(x, y, orientation, points)`, the whole pattern, tagged
`l9100`, a single shape, as in `dataset.017c7c7b.json`. `points` lists the
`[column, row]` of each of the pattern's cells in reading order: only its
colored cells, not a cell matrix. The rules read the input canvas's width from
`canvas_width`, which the solver declares at the start of every program.
Unconditional class-level rules decide the pattern's symmetry and turn it
into one point at the output origin:

```nuc
$Obj.tag = 'l7544'
$Obj.symmetric = all point in $Obj.points: $Obj.points.includes([canvas_width - 1 - point[0], point[1]])
$Obj.fill_color = 1 if $Obj.symmetric else 7
$Obj.x = 0
$Obj.y = 0
```

A pattern is symmetric when the mirror image of each of its points across the
canvas's vertical center line, in the same row and as far from the right edge
as the point is from the left, is one of its points too. The `all` quantifier
of NUC 62 states that once over the pattern's points, and `includes` compares
the mirrored `[column, row]` by deep equality (NUC 61). `l7544` is the single
point of `0ca9ddb6` and `d037b0a7`, used here only in the output state.
`symmetric` and `fill_color` are absent from the input states. Every training
pattern touches the left column, so `$Obj.x = 0` changes nothing in these
pairs and keeps the output position for patterns that do not; `$Obj.y = 0`
moves the fourth training pair's pattern up from row 1. The declarations
carry `#` comments, as the other datasets do. The
[README](../README.md#instruction-datasets) describes the dataset in full.

### Version 4 and the canvas width

Later on 4-Nov-2026 the user asked that every `nucleoid.run` call declare
`canvas_width` and `canvas_height`, so that datasets need not carry them.
Version 4 removes `canvas_width` from the class, the eight implementations,
and their snapshots, and the `symmetric` rule reads the solver's variable
instead of the property; the rule's meaning, a flip across the canvas's
center line, is unchanged. Regenerated with the accepted runtime, built at
`6d3acec`, from programs that start with the same canvas declarations as the
solver's `nucleoid.run` calls, every input and output state
equals version 3's without `canvas_width`, so `symmetric`, `fill_color`, and
the output origins are unchanged. Instance names, `points`, masks, pair grids,
and the output canvas are unchanged.

### Version 3 and the hint

On 4-Nov-2026 the third version replaced the second at the user's request,
with the hint "Also declaratively formulise $Obj.symmetric". It keeps version
2's single whole-pattern instance and `1 if $Obj.symmetric else 7`, and
derives `symmetric` by a class-level rule instead of carrying it as an input.
The caller read the hint as the user's request for the list of cells that the
derivation needs, as `dataset.5582e5ca.json`'s `parts` was requested; the
rule keeps version 2's meaning of `symmetric`, a flip across the canvas's
center line. The training pairs confirm the hint and contradict nothing.

The arc-dataset worker froze the rules from the training pairs before it read
the test pairs, and the same rules reproduce both. It ran each alternative on
training patterns with the accepted runtime before choosing the rule above:

| Alternative | Result | Why not chosen |
| --- | --- | --- |
| Nested `all`/`any` quantifiers comparing coordinates | Works | Longer; compares coordinate by coordinate |
| `every` with `includes` | Works | The same claim; the quantifier states it more directly |
| Build the mirror image with `map`, then test it | Works | One step more |
| `every` with a nested `some` callback | `ReferenceError: p is not defined` | An inner callback cannot read the outer parameter |
| A flat list of reading-order indices | Works | Positions encoded as numbers and decoded with `%` arithmetic |
| A flip of the pattern's own box, without `canvas_width` | Works | Changes version 2's meaning of `symmetric`; longer |
| A list of `{column, row}` records | Works | The same rule with more verbose data |

`/arc-purposal` requires the declarative, higher-order, and most expressive
solution, so the caller checked the rules against it before the run:
`symmetric` is one quantified statement over the pattern's points,
`fill_color` reads the derived property rather than the points, and no rule
restates another, so they were not sent back. The caller also replayed the
six training snapshots on the runtime, and each matched.

### Version 2 and the hint

Version 2 replaced the first version earlier on 4-Nov-2026, at the user's
request with the hint "Consider whole thing as a single instance, 1 if
$Obj.symmetric else 7". The training pairs confirmed both parts and
contradicted nothing. With one instance per pair and no list of cells,
nothing was left to derive `symmetric` from, so version 2 carried it as an
input property: effectively the deciding answer, which the solver's model had
to judge on each test pattern, allowed because the hint overrode the user's
rule against precomputed answers. Its worker found that a `points` list would
let accepted quantifiers derive it, which version 3 does.

### Versions

| Version | Source | Instances | Rules |
| --- | --- | --- | --- |
| 1 | `/arc-purposal 44f52bb0` in an earlier session, committed in `bca5ff6` | One per colored input cell, a point tagged `l7544` with `color` and `canvas_width`: 32 | `has_mirror` and `symmetric` derived over the point population, `fill_color`, and every point moved to the origin |
| 2 | `/arc-purposal 44f52bb0` with the hint "Consider whole thing as a single instance, 1 if $Obj.symmetric else 7" | One whole pattern per pair, with an input `symmetric`: 8 | `$Obj.tag = 'l7544'`, `fill_color`, `x` and `y`: the rules above without `symmetric` |
| 3 | `/arc-purposal 44f52bb0` with the hint "Also declaratively formulise $Obj.symmetric", committed in `6d3acec` | One whole pattern per pair, with `canvas_width` and `points`: 8 | The five rules above, with `$Obj.canvas_width` in `symmetric` |
| 4 | The user's request that every `nucleoid.run` call declare `canvas_width` and `canvas_height` | One whole pattern per pair, with `points` only: 8 | The five rules above |

Version 1's rules, whose `@first` reads of [NUC 53](../../docs/nuc-0053.md)
kept the mirror test on the input coordinates after the last two rules moved
the point:

```nuc
$Obj.has_mirror = Obj.some(other => other.color == $Obj.color and other.y@first == $Obj.y@first and other.x@first == $Obj.canvas_width - 1 - $Obj.x@first)
$Obj.symmetric = Obj.every(point => point.has_mirror)
$Obj.fill_color = 1 if $Obj.symmetric else 7
$Obj.x = 0
$Obj.y = 0
```

### Gestalt review

On 5-Nov-2026 the dataset was checked against the gestalt requirement, which
`/arc-purposal` and the arc-dataset profile added on 4-Nov-2026, after this
dataset was written: start from the big picture, the figures each grid shows,
and go down to single cells only when that cannot express what the training
pairs show. Version 4 meets it. Each training input shows one pattern, the
whole pattern is the object, and its `points` list is data that the symmetry
rule quantifies over, not separate objects. Version 1's one point per colored
cell was the pixel-level start that the requirement now rules out, and the
user's hint for version 2 moved the model to the whole pattern. Nothing needs
to change.

### Standard entries

On 5-Nov-2026, at the user's request, every ARC dataset moved to the standard
object entries `x`, `y`, `width`, `height`, and `orientation`. `width` and
`height` are the column and row counts of the object's input bounding box. An
orientation change alone leaves them unchanged, and a rule changes them only
when the shape itself changes size, reading the input with `@first`. Every
implementation now passes the input box's `width` and `height` after `y`, and
the class and rules read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, points: list):
$Obj.tag = 'l7544'
$Obj.width = 1
$Obj.height = 1
$Obj.symmetric = all point in $Obj.points: $Obj.points.includes([canvas_width - 1 - point[0], point[1]])
$Obj.fill_color = 1 if $Obj.symmetric else 7
$Obj.x = 0
$Obj.y = 0
```

Two rules, `$Obj.width = 1` and `$Obj.height = 1`, give the single output cell
its size; the symmetry rule still reads `canvas_width`. The migration worker
regenerated every snapshot with the accepted runtime at `491512d`, and the
caller replayed every pair offline against the unchanged grids, masks,
positions and instance names. No solver run has measured this version yet.

### Orientation convention

On 6-Nov-2026 the user asked `/arc-purposal` to make `orientation` consistent
across all 29 instruction datasets, with a reference of eight directed 3-cell
lines, each of which points toward its head. Every state now takes the
direction its own shape points, by the convention in the
[README](../README.md#3-extract-instances): a line toward its head or along
its axis, a corner or chevron toward its vertex, and anything else 0, while a
turn adds its angle. Every dataset's first declaration also carries one shared
comment line, directly above its class, that states the convention for the
model:

```nuc
# Orientation is the direction an object points, in degrees clockwise from north (0 up, 90 right, 180 down, 270 left)
```

One of the eight patterns changed: the sixth training pattern is a corner
whose full top row and right column meet at the top-right vertex of its box,
so its input is 45. Every output is a single point, 0, so one new
unconditional rule, `$Obj.orientation = 0`, sets it; without it, the corner's
45 would carry into its point. The other patterns, a vertical line in the
second test pair and six shapes that are neither lines, corners, nor chevrons,
stay 0. The rules now read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, points: list):
$Obj.tag = 'l7544'
$Obj.width = 1
$Obj.height = 1
$Obj.orientation = 0
$Obj.symmetric = all point in $Obj.points: $Obj.points.includes([canvas_width - 1 - point[0], point[1]])
$Obj.fill_color = 1 if $Obj.symmetric else 7
$Obj.x = 0
$Obj.y = 0
```

The grids, masks, positions, instance names, tags, and every other property
are as before; only the orientation values and the new rule changed, so the
world model keeps its level.

The arc-dataset worker made the change in an external staging directory with
the accepted runtime at `d3413e6` (last runtime change `7096171`), and every
snapshot reruns byte for byte on it. The caller's own offline check passed on
the staged file and again after integration: the pairs, grids, masks,
positions, and instance names are as before, every state's orientation matches
the convention's labeller, every snapshot replays on that runtime, and
`document()` loads the dataset with the other 28. No NUC was requested, so no
proposal strategy was selected and strategy learning did not apply. At the
user's choice, no solver run has measured this version.

### Letter colors

On 8-Nov-2026, at the user's request, every instruction dataset started
writing its colors as letters instead of numbers. `0` stays `0`, and every
other color is a letter of `ABCDEFGHI`, ranked by how often it occurs across
all of the dataset's input and output matrices, training and test pairs
together: `A` for the most used, then `B`, and so on, a tie going to the color
read first, as `Matrix.silhouette` ranks one matrix. This dataset writes its
colors as letters ranked by count: 2 as `A`, 1 as `B`, and 7 as `C`. Mapping
the letters back reproduces the puzzle's pairs cell for cell.

The pair grids, both instance masks, the implementations, and the snapshots
use those letters, and the class and rules name the same colors by letter.
Only the color literals changed, and the changed declarations now read:

```nuc
$Obj.fill_color = 'B' if $Obj.symmetric else 'C'
```

Every snapshot was regenerated with the accepted runtime at `adc282a` and
equals its earlier snapshot with its colors replaced by their letters, so the
rules behave as before; instance names, positions, sizes, orientations, and
tags are unchanged. `Matrix.silhouette` now also takes letters, so the
orientation call's few-shot crops read exactly as before. No solver run has
measured this version, so its difference is unknown, not zero.

### Is assignments

On 8-Nov-2026 the user asked to apply [NUC 93](../../docs/nuc-0093.md) and
[NUC 86](../../docs/nuc-0086.md) to every dataset in `src/dataset`. Every
assignment in the declarations and implementations now uses `is`, the opt-in
assignment of NUC 93, and a quoted word that was a whole value, or the whole
right operand of an `is` comparison, lost its quotes:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, points: list):
    this.x is x
    this.y is y
    this.width is width
    this.height is height
    this.orientation is orientation
    this.tag is l9100
    this.points is points

$Obj.tag is l7544

$Obj.width is 1

$Obj.height is 1

$Obj.orientation is 0

$Obj.symmetric is all point in $Obj.points: $Obj.points.includes([canvas_width - 1 - point[0], point[1]])

$Obj.fill_color is 'B' if $Obj.symmetric else 'C'

$Obj.x is 0

$Obj.y is 0
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines any of `l9100` and `l7544`, so those words
read as their own text. A string inside a larger value keeps its quotes, as in
`$Obj.fill_color is 'B' if $Obj.symmetric else 'C'`, because a word must be
the whole value. Implementations construct their instances with `is` as well,
as in
`objaefa2ef1a32f is Obj(x=0, y=0, width=3, height=3, orientation=0, points=[[0, 0], [2, 0], [1, 1], [0, 2], [2, 2]])`.
Only the spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `objaefa2ef1a32f is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
8 input and 8 output snapshots of the 8 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number again, as the puzzle's pairs hold it,
turning `A` back into 2, `B` into 1, and `C` into 7. The pair grids, both
instance masks, and the snapshots hold numbers. The changed declarations now
read:

```nuc
$Obj.fill_color is 1 if $Obj.symmetric else 7
```

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 8 input and 8 output snapshots of the 8 pairs replay, each
equal to its letter snapshot with every letter read as its number. The pair
grids equal the puzzle's pairs cell for cell, and the grids, masks, and
snapshots are again those of the version before the letters.
`Matrix.silhouette` again takes only the colors 0 to 9, and the orientation
calls' few-shot crops read exactly as they did with letters, because the
counts that rank them are unchanged. No NUC was requested, so no proposal
strategy was selected and strategy learning did not apply. No solver run has
measured this version, so its difference is unknown, not zero.

### Volume

On 17-Nov-2026, at the user's request, `volume` joined the standard object
entries as the sixth, after `orientation`: the number of nonzero cells in the
object's input mask, not the area of its bounding box. The solver's
`init_class` in `src/lib/llm.ts` declares it, `Matrix.locate` measures it, and
`object.implementation` receives the measured count as `input_volume`. The
class takes `volume: int` right after `orientation: int` and sets
`this.volume is volume` right after `this.orientation is orientation`, and
every implementation passes it right after `orientation`:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, points: list):
objaefa2ef1a32f is Obj(x=0, y=0, width=3, height=3, orientation=0, volume=5, points=[[0, 0], [2, 0], [1, 1], [0, 2], [2, 2]])
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 8 input and 8 output snapshots of the 8 pairs replay, each
equal to its previous snapshot with `volume` added. The grids, masks,
positions, and instance names are unchanged, and every form the dataset uses
was already in the [dataset grammar](../arc.ebnf). No NUC was requested,
so no proposal strategy was selected and strategy learning did not apply. No
solver run has measured this version, so its difference is unknown, not zero.

### Optional tag

On 22-Nov-2026, at the user's request, the class takes its tag as an optional
constructor parameter right after `volume`. Its default is the initial tag
that `this.tag is l9100` used to set, and the constructor stores it with
`this.tag is tag`:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l9100', points: list):
```

No implementation passes `tag`, so every instance takes the default and its
input state still has the tag `l9100`. Offline, with the accepted runtime at
`82fd893` (last runtime change `28eb973`), all 8 input and 8 output snapshots
of the 8 pairs replay unchanged, and the declarations, implementations, grids,
masks, and instance names are unchanged. The [dataset grammar](../arc.ebnf)
now derives the default. The default keeps its quotes: accepted Nucleoid takes
only a literal as a parameter default and rejects the bare `tag: str = l9100`
with `SyntaxError`, so a quote-free spelling would need a NUC.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind instead of tag

On 24-Nov-2026, at the user's request, the property that names the object's
geometry is called `kind` instead of `tag`. It acts as a child class that the
rules assign declaratively, since Nucleoid never converts an instance to
another class. The class takes `kind: str = 'l9100'` and stores it with
`this.kind is kind`, and its rules move instances to the kind `l7544` with
`$Obj.kind is`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 8 input and 8 output snapshots of the 8 pairs replay unchanged
apart from that key, and the old and new datasets replay alike. The dataset
differs from the old one only in its 20 uses of the name, byte for byte.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind guards and unknown use case

On 27-Nov-2026, at the user's request, every instruction dataset took the
pattern of `dataset.27a28665.json`. The class default is now
`kind: str = 'default'`, which names no geometry, and every implementation
passes its object's kind, here `kind=l9100`, the old default. Every rule now
transforms only that kind:

```nuc
if $Obj.kind is l9100:
    $Obj.kind is l7544
    $Obj.width is 1
    $Obj.height is 1
    $Obj.orientation is 0
    $Obj.symmetric is all point in $Obj.points: $Obj.points.includes([canvas_width - 1 - point[0], point[1]])
    $Obj.fill_color is 1 if $Obj.symmetric else 7
    $Obj.x is 0
    $Obj.y is 0
    $Obj.volume is $Obj.width * $Obj.height
```

At the user's request the guard reads the live kind, which gives the same states
although the rules change the kind. Rules that share a guard sit in one
`if` block, because a class-level `if` replaces an earlier one with the same
condition text. An object of any other kind, `unknown`, `default`, or an
invented one, matches no rule and keeps its input state, so the dataset needs no
rule of its own for it.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 3 by 3 object of 5 cells in color 2 at x 0, y 0 on a 3 by 3 canvas, at
orientation 0, constructed as `obj69fa9a05ccce is Obj(x=0, y=0, width=3,
height=3, orientation=0, volume=5, kind=unknown, points=[[0, 0], [1, 0], [2, 0],
[1, 1], [1, 2]])`. Its output state equals its input state.

Every existing snapshot keeps its value. The arc-dataset worker regenerated them
with the accepted runtime that `a880e06d` carries, which writes `kind` right
after `id`, where the rename from `tag` on 24-Nov-2026 had left it in `tag`'s
place; the caller replayed every snapshot offline on the same runtime. The
[dataset grammar](../arc.ebnf) lost the `=` assignment and the nullish
coalescing, which no dataset uses any more. No NUC was requested, so no proposal
strategy was selected, and no solver run has measured this version, so its
difference is unknown, not zero.

### Object and o names

On 27-Nov-2026, at the user's request, the class is called `Object` instead of
`Obj`, and every instance name starts with `o` instead of `obj`, so
`objaefa2ef1a32f` is now `oaefa2ef1a32f`. Class references read `$Object`, and
the solver's state queries read `Object[:]`; the sections above keep the
spelling of their time. Every snapshot replays with the new names, with no other
change, and the [dataset grammar](../arc.ebnf) names no class, so it is
unchanged.

### Kind first

On 27-Nov-2026, at the user's request, `kind` moved to the front. The class
takes `kind: str = 'default'` as its first parameter, before the standard
entries `x`, `y`, `width`, `height`, `orientation`, and `volume`, and its body
sets `this.kind is kind` first, while every implementation passes its kind
first, as in
`oaefa2ef1a32f is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=5, points=[[0, 0], [2, 0], [1, 1], [0, 2], [2, 2]])`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Kinds never change

On 27-Nov-2026, at the user's request, no rule changes `kind` any more. The
statement `$Object.kind is l7544` left the `if $Object.kind is l9100:` block, so
each pattern keeps its input kind, `l9100`, in its output state, and the guard
reads the live kind, which never changes. The rules now read:

```nuc
if $Object.kind is l9100:
    $Object.width is 1
    $Object.height is 1
    $Object.orientation is 0
    $Object.symmetric is all point in $Object.points: $Object.points.includes([canvas_width - 1 - point[0], point[1]])
    $Object.fill_color is 1 if $Object.symmetric else 7
    $Object.x is 0
    $Object.y is 0
    $Object.volume is $Object.width * $Object.height
```

An offline replay on the accepted runtime reproduces every stored state except
`kind`: each instance's `output_value.kind` now equals its `input_value.kind`,
and no other value changed. No NUC was requested, so no proposal strategy was
selected, and no solver run has measured this version, so its difference is
unknown, not zero.

### Unknown use case removed

On 28-Nov-2026, at the user's request, the synthesized use case left the
dataset, because not every dataset needs one. Its pair, which
[Kind guards and unknown use case](#kind-guards-and-unknown-use-case)
describes, held one object of kind `unknown`, `o69fa9a05ccce`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 6 training pairs and its 2 test pairs, with
8 instances. Every remaining pair, instance, snapshot, and rule is unchanged
byte for byte, and [`dataset.pdf`](../dataset.pdf) was regenerated. The
[dataset grammar](../arc.ebnf) is unchanged, because the remaining
implementations use every form that the use case's did. Only
`dataset.27a28665.json` keeps one, because a rule of its own,
`if $Object.kind is unknown:`, gives that use case's point color 0. No NUC was
requested, so no proposal strategy was selected, and no solver run has measured
this version, so its difference is unknown, not zero.

### Grid first

On 29-Nov-2026, at the user's request, the class takes `grid` first, before
`kind`: the object's input cells, its input mask cropped to its nonzero
bounding box, with `0` where the box holds no cell of the object. Its body
sets `this.grid is grid` first, and every implementation passes its object's
grid first, as in
`oaefa2ef1a32f is Object(grid=[[2, 0, 2], [0, 2, 0], [2, 0, 2]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=5, points=[[0, 0], [2, 0], [1, 1], [0, 2], [2, 2]])`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 8 implementations gained `grid`, and every snapshot replays
with the added `grid` and no other change.
The [dataset grammar](../arc.ebnf) now allows a list literal with one
item, as in this dataset's `[[2, 0, 2]]`.
No solver run has measured the change, so its difference is unknown, not
zero.

### Validation rule

On 2-Dec-2026, at the user's request ("Add validation rule and if fails throw
error in each dataset, but try to make it more declarative"), the declarations
open with a validation rule, which throws when an object, whatever its kind,
breaks the assumption that the rules make:

```nuc
if $Object.points.length is not $Object.volume@first:
    throw 'Object points {{$Object.points}} do not list the {{$Object.volume@first}} cells of grid {{$Object.grid}}'
```

It holds every pattern's `points`, the list that the symmetry rule reads, to
one point per cell: as many points as its input `volume`, the number of nonzero
cells in its grid. It reads the input volume with `@first`, because the rule
below sets the output volume to 1. A pattern whose `points` leave out or add a
cell runs the body,
`throw 'Object points {{$Object.points}} do not list the {{$Object.volume@first}} cells of grid {{$Object.grid}}'`,
and stops the run. Every pattern of the dataset lists each of its cells once,
so the rule throws for none of them, and every snapshot is unchanged. An
offline replay with the rule in place reproduced all 8 stored output states.
The first training implementation with its last point left out stops the
program with
`Object points [[0,0],[2,0],[1,1],[0,2]] do not list the 5 cells of grid [[2,0,2],[0,2,0],[2,0,2]]`,
along with the line and column of that implementation. The rule also held when
every object of every pair was moved one cell right and down and turned a
quarter turn, as synthesis does, and encoded from its own cells. For it, the
[dataset grammar](../arc.ebnf) gained messages with several interpolations. The
message and the class default `'default'` are the dataset's only quotes; its
spaces and braces leave no bare-word spelling, so no quote-free NUC was
started. [`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has
measured this version, so its difference is unknown, not zero.

On 22-Dec-2026, the point-count check kept its comparison with the input
volume. Its exception now identifies the pattern by ID without printing
either the points or the grid.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rules of all datasets
were reviewed, and this one stays unchanged, because it is logical: the
symmetry rule reads `points`, a list that the model writes and the solver
cannot measure as it measures `volume`, so a list with a point too few or too
many could decide the fill color wrongly without any error. The review removed
the rule from twenty-one of the 34 datasets and trimmed three, so the few-shot
context no longer shows a validation rule in every dataset; the
[README](../README.md#instruction-datasets) says when a dataset has one. In an
offline probe, a pattern of volume 5 with four points threw the rule's message
with the object's ID, and the rule held again for every object of every pair
moved one cell right and down and turned a quarter turn, as synthesis does.
The dataset itself did not change, and no solver run has measured the reviewed
set, so its difference is unknown, not zero.

## Runs

| Date | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 4-Nov-2026 09:28 UTC | 1 | Accepted `a4d4c4a`, local | 1 | Unknown: `Error: OPENROUTER_API_KEY is required` | 0.6s |
| 4-Nov-2026 15:17 UTC | 2 | Accepted `a4d4c4a`, local | 0 | 0 | 2m 53.9s |
| 4-Nov-2026 15:40 UTC | 3 | Accepted `628b0ad`, local | 0 | 0 | 1m 46.4s |

Each run was `bun start 44f52bb0` from `arc/`, run once by its own
`/arc-purposal` invocation with a 30-minute limit and `NUCLEOID_EXECUTABLE`
unset, using the primary checkout's debug runtime (`nucleoid 1.0.0`). The
first stopped in the analyzer's first model call, where
`src/lib/openrouter.ts` raised `OPENROUTER_API_KEY is required`, before any
model request, prediction or score, so its difference is unknown, not zero.
The second ran at `657f0de` on the binary built at `a4d4c4a`, since no Rust
source had changed. Before the third, `cargo build` rebuilt the runtime at
`628b0ad`, whose changes since `a4d4c4a` are unit-test code only. In the
second and third runs, the runtime's hash and the dataset's were the same
before and after the run. Each exit status is the difference score, neither
scored run's log records an error, and elapsed is the solver's own report.
Each invocation authorizes one run, so none was repeated. Version 4 has not
been run; measuring it takes a new `/arc-purposal 44f52bb0` invocation.

None of these runs measured the orientation version of 6-Nov-2026: the user
chose offline verification for the batch, so its difference is unknown, not
zero.

## Open items

- **The runs saw the answer.** Resolved on 6-Nov-2026: the user decided this
  is intended, because the datasets are being prepared as few-shot examples
  and runs at this stage are not yet held-out tests. The ARC instructions now
  say so, and the suggested change to keep the running puzzle's test pairs out
  of `document(puzzle_id)` is withdrawn. `src/lib/llm.ts` sends
  `document(puzzle_id)` as few-shot context, and `src/dataset/dataset.ts`
  discards `puzzle_id`. The second and third runs' prompts therefore held this
  dataset's two annotated test pairs: their expected outputs and each test
  instance's implementation, with `symmetric` in version 2 and `canvas_width`
  and `points` in version 3. Neither exact match shows that the rules were
  inferred from the training pairs or that the model read the test patterns
  itself.
- **`points` is a list of pairs.** It holds only the pattern's colored cells,
  so it is not a grid or mask, but it is a list of `[column, row]` pairs
  rather than a flat list of single values. A flat list of reading-order
  indices also works, with `%` arithmetic to decode positions. Confirm that
  the list of pairs is acceptable.
- **Canvas size, resolved by version 4.** Before version 4, `canvas_width`
  was an input the solver's model had to supply for the test instance, while
  `value()` in `src/visualizer.ts` sends the model only the cropped pattern
  and its `input_x` and `input_y`, not the canvas size. Since 4-Nov-2026
  every `nucleoid.run` call declares `canvas_width` and `canvas_height` at the
  start of its program, from the test input in the visualizer, and version 4
  reads `canvas_width` from there, so the model no longer supplies it. This
  replaces the earlier suggestion, also in the `d037b0a7` and `6150a2bd`
  records, to pass the test input's row and column counts to
  `visualizer.value`.
- **Messages are not JSON-only.** `src/lib/llm.ts`, `src/analyzer.ts`, and
  `src/visualizer.ts` wrap JSON in text labels such as `few_shot:` and
  `input_x:`, while the ARC instructions require every message to parse as one
  JSON document. Suggested, not applied: build each message with
  `JSON.stringify` of one data object.
- **Comments in declarations.** Resolved on 6-Nov-2026: the user decided that
  natural-language `#` comments may reach the model only as part of
  `declarations`, and the ARC instructions now say so. Datasets with and
  without such comments both follow them, so nothing needs to change. On
  7-Nov-2026 the user also allowed them in `implementation`, and each
  implementation in this dataset now opens with comment lines that describe
  its object.
- **Test-pair facts.** Since `feef5f81`, `arc/README.md` had described a
  `dataset.44f52bb0.json` that was never committed, including facts about its
  test pairs. For version 1, `/arc-dataset` read that paragraph during its
  required README review, before the caller warned it, and updated it in
  place. For versions 2 and 3, the worker's README review read the previous
  version's paragraph, which describes the test pairs, before it froze the
  rules from the training pairs. Version 2's handoff also described one test
  input's shape and verdict; version 3's reported its test checks as pass or
  fail only. The caller read no test entry, and nothing from these facts
  changed a dataset or reached another agent or a run.
- **Stale references elsewhere.** The `dataset.27a28665.json` paragraph in
  `arc/README.md` says `l7544` is used as in `dataset.44f52bb0.json` "in both
  states"; since version 2, this dataset uses it only in the output state.
  The README also still describes `0d3d703e` and `27a28665`, which have no
  datasets, and lists `27a28665` among the `FIT` datasets, and
  [`ARC-NUC-d037b0a7.md`](ARC-NUC-d037b0a7.md) still says this dataset does
  not exist. They are outside this dataset's paragraph and were left as they
  are.
- **The first run had no model credential.** That process had no
  `OPENROUTER_API_KEY` in its environment; the later runs' processes reached
  the model.
- **Committed.** Version 1, its README paragraph, the workflow entry, the
  solver's default puzzle and this record's first version were committed in
  `bca5ff6`. Version 2 was never committed. Version 3, its README paragraph
  and that update were committed in `6d3acec`. Version 4, its README
  paragraph, the solver change in `src/analyzer.ts`, `src/visualizer.ts`, and
  `src/app.ts`, and this update were committed in `f771c15`.
- **Orientation version unmeasured.** No solver run has measured the
  6-Nov-2026 orientation version, so whether consistent orientation labels
  change this puzzle's result is unknown.
- **Letter version withdrawn.** No solver run measured the 8-Nov-2026 letter
  version before the user reverted it the same day. The dataset writes its
  colors as numbers again, as the solver sends this puzzle's own grids, and
  no solver run has measured that version either, so its difference is
  unknown.
- **The `is` assignment version is unmeasured.** No solver run has used the
  8-Nov-2026 version with `is` assignments and bare words, so its effect on
  this puzzle's result is unknown. Every run's few-shot context now shows bare
  words beside quoted strings, and a word reads as its text only as a whole
  value: a model that writes one inside a larger value, such as
  `$Obj.fill_color is A if $Obj.symmetric else C`, gets a `ReferenceError`.
- **The kind-guard version is unmeasured.** No solver run has measured the
  27-Nov-2026 version with kind guards and its unknown use case, so its effect
  on this puzzle's result is unknown.
- **The version without the use case is unmeasured.** No solver run has
  measured the 28-Nov-2026 version, so whether dropping the use case changes
  this puzzle's result is unknown.
- **The validation version is unmeasured.** No solver run has measured the
  2-Dec-2026 version or its 22-Dec-2026 revisions, so whether its validation
  rule changes this puzzle's result, or ever stops one of its runs, is
  unknown.
  - A run needs a runtime from `73877d08` on, which holds NUC 187, so that the
    message shows the object's ID.
  - Since 22-Dec-2026 thirteen of the 34 datasets have a validation rule, this
    one among them, and the others have none, so a run's few-shot context
    shows one only where a transformation depends on an assumption, and the
    model may write its own. The solver catches a thrown error in learning and
    prediction, where the attempt fails and retries, and in synthesis, where
    it does not retry: a rule that a moved and turned copy breaks, for example
    because the model encodes the copy inconsistently, drops that synthesized
    pair, and synthesis continues with the next one. This dataset's own rule
    holds for every consistently encoded copy.
