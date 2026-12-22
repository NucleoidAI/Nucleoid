# ARC-NUC-017c7c7b -- Periodic Pattern Continuation

Progress record for ARC training puzzle `017c7c7b`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/017c7c7b.json`](../data/training/017c7c7b.json) |
| Instruction dataset | [`dataset.017c7c7b.json`](../dataset/dataset.017c7c7b.json): the puzzle's 3 original training pairs and its test pair, one whole-pattern instance each (4 instances); version 3, which is version 2 without its `resume_row` rule (version 1 had 36 point instances); committed in `a5a793d` and moved to the standard entries in `521aa3c`; shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; since 27-Nov-2026 no rule changes `kind`, so every output keeps its input kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested for any version, so no proposal strategy was selected; versions 2 and 3 use the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md) |
| Solver changes | None; one suggested change awaits review, not applied; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 2 local runs on 4-Nov-2026: version 1 exit 2, version 2 exit 0; version 3 not run; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a 6 by 3 canvas holding one color-1 pattern that
repeats down the canvas: every 4 rows in the first training pair, every 2 in
the second, and every 3 in the third. The output is 9 by 3, one and a half
times the input's height. It continues the same pattern down to the ninth
row, with every cell recolored 2. Appending the input's first three rows
would reproduce the second and third training outputs but not the first,
whose pattern repeats every four rows, so the period must be found. The third
training output keeps an empty right column, which `FIT` would crop, so the
dataset is `EXACT`.

## Gestalt overview

- **Whole grid.** A narrow 6 by 3 canvas holds one color-1 pattern from its
  top row to its bottom row; the output is a taller 9 by 3 canvas.
- **Figures.** One figure per grid, the whole pattern, whose cells all touch
  through edges or corners. It reads as a motif of rows repeated down the
  canvas, a motif 4, 2, and 3 rows tall in the three training pairs.
- **Relations.** The pattern relates only to itself: its rows repeat every
  `period` rows, and nothing else is on the canvas.
- **Change.** The whole pattern grows down to one and a half times its
  height, continuing its own rhythm rather than repeating its top rows, and
  turns color 2 as one.
- **World model.** One object per pair, the whole pattern, measured by its
  `height` and `period`. Version 1's one point per cell was finer than the
  figure, and the user's hint for version 2 moved the model to the whole
  pattern.

## Dataset

The dataset holds the three original training pairs in source order, followed
by the original test pair at the same level. In every input the color-1 cells
form one pattern whose cells touch through edges or corners, only through
corners in the second training pair. Each pair has one instance of
`Obj(x, y, orientation, color, height, period)`, tagged `l9100`, a single
shape, as in `dataset.6150a2bd.json`. `height` is the height of the pattern's
box, 6 rows in every training pair, and `period` is the number of rows after
which the pattern starts over: 4, 2, and 3 in the training pairs. Both are
scalars measured on the pattern's own box; no object carries a cell matrix or
a parts list. Unconditional class-level rules grow the pattern:

```nuc
$Obj.tag = 'l8384'
$Obj.extension_direction = 'down'
$Obj.height = $Obj.height@first * 3 / 2
$Obj.color = 2
```

`l8384` is a new tag for a pattern whose rows repeat every `period` rows down
to its height, so output row `r` is input row `r mod period`, recolored. The
first added row repeats row 2 in the first training pair and row 0 in the
others. `height` grows to one and a half times its first value, 9 rows,
through the self-anchor of NUC 55. `x` and `y` stay at the box's top-left
origin, and orientation is 0 in both states. `extension_direction` is absent
from the input states. Like the other datasets, the declarations carry `#`
comments. The [README](../README.md#instruction-datasets)
describes the dataset in full.

### Version 2 and the hint

On 4-Nov-2026 the second version replaced the first at the user's request,
with the hint "Consider it is single instance and extend 1.5 to the down with
first half". The training pairs confirm one instance per pair, since all of a
pattern's cells touch, and the growth to one and a half times its height. They
contradict "with first half": appending the pattern's top three rows would
reproduce the second and third training outputs but not the first, whose
pattern repeats every four rows, so its added rows repeat its rows 2 to 4.
Version 2's rules therefore resumed the pattern at a derived `resume_row`
rather than at its top row. The hint does not mention the recolor to 2, which
every training pair shows.

Version 1's rules derived the period from the population of its point
instances. With one instance per pair and no approved list of cells, nothing
is left to derive it from, so version 2 carries `period` as an input property,
measured like `height`, as `dataset.9af7a82c.json` carries `cell_count`. The
solver's model must therefore measure the period on the test pattern when it
writes the test instance. Version 2 also replaces version 1's `canvas_height`
with the pattern's own `height`, which the cropped mask the solver sends
shows.

The arc-dataset worker wrote every version and its README paragraph. Each
time it fixed the rules from the training pairs before reading the test pair,
and the same rules reproduce the test pair. No version needed a Nucleoid
enhancement. The first invocation also added `017c7c7b` to the
**ARC puzzle report** workflow's `ARC_PUZZLES` list.

### Version 3

After version 2's run, the user asked whether `resume_row` was needed. It was
not: `height@first % period` restates what `period` and the first height
already determine, no other rule reads it, and the solver's TypeScript reads
only `x` and `y` from an output state, leaving the rest to the model that
draws the output grid. At the user's request, version 3 drops that rule and
its property and keeps everything else of version 2. The worker regenerated
the output snapshots with the same runtime, and only `resume_row` left them.
The user also added to `/arc-purposal` the requirement to always go with the
declarative, higher-order, and most expressive solution. The worker applied it
by changing nothing beyond `resume_row` and suggested further candidates,
listed under the open items. Version 3 has not been run.

While that question was being answered, a repository search by the caller
printed the dataset's test-pair output state. Nothing was taken from it: it
reached no agent, and version 3's change was the user's decision, argued from
the training pairs.

### Versions

| Version | Source | Instances | Rules |
| --- | --- | --- | --- |
| 1 | `/arc-purposal 017c7c7b`, without a hint | One per nonzero input cell, a point tagged `l7544` with `color` and `canvas_height`: 36, with 9, 9, 8, and 10 per pair | `period` derived from the point population; every point repeated down its column, tagged `l2235` |
| 2 | `/arc-purposal 017c7c7b` with the hint "Consider it is single instance and extend 1.5 to the down with first half" | One whole pattern per pair, with `color`, `height`, and `period`: 4 | The four rules above and `$Obj.resume_row = $Obj.height@first % $Obj.period` |
| 3 | The user's request, after version 2's run, to simplify | As in version 2: 4 | The four rules above |

Version 1's rules found the period with the `all` and `any` quantifiers of
[NUC 62](../../docs/nuc-0062.md), whose conditions are evaluated in place and
so can read the filter callback's `start` parameter, which an arrow callback
nested in another cannot:

```nuc
$Obj.period = min of Obj.filter(start => start.y > 0 and all point in Obj: (point.y + start.y >= point.canvas_height or any twin in Obj: twin.x == point.x and twin.y == point.y + start.y) and (point.y < start.y or any twin in Obj: twin.x == point.x and twin.y == point.y - start.y)).map(start => start.y)
$Obj.output_height = $Obj.canvas_height * 3 / 2
$Obj.tag = 'l2235'
$Obj.repeat_direction = 'down'
$Obj.repeat_count = Math.floor(($Obj.output_height - 1 - $Obj.y) / $Obj.period) + 1
$Obj.color = 2
```

### Gestalt review

On 5-Nov-2026 the dataset was checked against the gestalt requirement, which
`/arc-purposal` and the arc-dataset profile added on 4-Nov-2026, after this
dataset was written: start from the big picture, the figures each grid shows,
and go down to single cells only when that cannot express what the training
pairs show. Version 3 meets it. Each training input shows one pattern whose
cells all touch, and that whole pattern is the one object, measured by its
`height` and `period`. Version 1's one point per cell was the pixel-level
start that the requirement now rules out, and the user's hint for version 2
moved the model to the whole pattern. Nothing needs to change.

### Standard entries

On 5-Nov-2026, at the user's request, every ARC dataset moved to the standard
object entries `x`, `y`, `width`, `height`, and `orientation`. `width` and
`height` are the column and row counts of the object's input bounding box. An
orientation change alone leaves them unchanged, and a rule changes them only
when the shape itself changes size, reading the input with `@first`. Every
implementation now passes the input box's `width` and `height` after `y`, and
the class and rules read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: int, period: int):
$Obj.tag = 'l8384'
$Obj.extension_direction = 'down'
$Obj.height = $Obj.height@first * 3 / 2
$Obj.color = 2
```

No rule changed: the existing `$Obj.height = $Obj.height@first * 3 / 2`
already grows the pattern the standard way, and the class's `height` moved
into the standard position. The migration worker regenerated every snapshot
with the accepted runtime at `491512d`, and the caller replayed every pair
offline against the unchanged grids, masks, positions and instance names. No
solver run has measured this version yet.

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

This dataset's labels already followed the convention, as the labeller
confirmed: the pattern and its continuation have no direction, so both states
are 0. Only the comment line changed, so the class, the rules, the grids,
masks, positions, instance names, implementations, and snapshots are as
before, and the gestalt overview above still holds.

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
colors as letters ranked by count: 2 as `A` and 1 as `B`. Mapping the letters
back reproduces the puzzle's pairs cell for cell.

The pair grids, both instance masks, the implementations, and the snapshots
use those letters, and the class and rules name the same colors by letter.
Only the color literals changed, and the changed declarations now read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: str, period: int):
$Obj.color = 'A'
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: str, period: int):
    this.x is x
    this.y is y
    this.width is width
    this.height is height
    this.orientation is orientation
    this.tag is l9100
    this.color is color
    this.period is period

$Obj.tag is l8384

$Obj.extension_direction is down

$Obj.height is $Obj.height@first * 3 / 2

$Obj.color is A
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines any of `l9100`, `l8384`, `down`, and `A`, so
those words read as their own text. Implementations construct their instances
with `is` as well, as in
`obj7868bfbcdc17 is Obj(x=0, y=0, width=3, height=6, orientation=0, color='B', period=4)`,
and keep their quoted keyword arguments, which are not assignments. Only the
spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `obj7868bfbcdc17 is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
4 input and 4 output snapshots of the 4 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number again, as the puzzle's pairs hold it,
turning `A` back into 2 and `B` into 1. The pair grids, both instance masks,
the implementations' `color` arguments, and the snapshots hold numbers, and
`color` is an `int` parameter again. The changed declarations now read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: int, period: int):

$Obj.color is 2
```

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 4 input and 4 output snapshots of the 4 pairs replay, each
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int, period: int):
obj7868bfbcdc17 is Obj(x=0, y=0, width=3, height=6, orientation=0, volume=9, color=1, period=4)
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 4 input and 4 output snapshots of the 4 pairs replay, each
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l9100', color: int, period: int):
```

No implementation passes `tag`, so every instance takes the default and its
input state still has the tag `l9100`. Offline, with the accepted runtime at
`82fd893` (last runtime change `28eb973`), all 4 input and 4 output snapshots
of the 4 pairs replay unchanged, and the declarations, implementations, grids,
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
`this.kind is kind`, and its rules move instances to the kind `l8384` with
`$Obj.kind is`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 4 input and 4 output snapshots of the 4 pairs replay unchanged
apart from that key, and the old and new datasets replay alike. The dataset
differs from the old one only in its 12 uses of the name, byte for byte.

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
    $Obj.kind is l8384
    $Obj.extension_direction is down
    $Obj.height is $Obj.height@first * 3 / 2
    $Obj.color is 2
```

At the user's request the guard reads the live kind, which gives the same states
although the rules change the kind. Rules that share a guard sit in one
`if` block, because a class-level `if` replaces an earlier one with the same
condition text. An object of any other kind, `unknown`, `default`, or an
invented one, matches no rule and keeps its input state, so the dataset needs no
rule of its own for it.

Its output states still keep their input `volume`, the known gap that awaits the
user's decision; the guard changes none of them.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 3 by 3 object of 3 cells in color 1 at x 0, y 0 on a 3 by 6 canvas, at
orientation 135, constructed as `objc86db86eda32 is Obj(x=0, y=0, width=3,
height=3, orientation=135, volume=3, kind=unknown, color=1, period=3)`. Its
output state equals its input state.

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
`obj7868bfbcdc17` is now `o7868bfbcdc17`. Class references read `$Object`, and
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
`o7868bfbcdc17 is Object(kind=l9100, x=0, y=0, width=3, height=6, orientation=0, volume=9, color=1, period=4)`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Kinds never change

On 27-Nov-2026, at the user's request, no rule changes `kind` any more. The
statement `$Object.kind is l8384` left the `if $Object.kind is l9100:` block, so
each pattern keeps its input kind, `l9100`, in its output state, and the guard
reads the live kind, which never changes. The rules now read:

```nuc
if $Object.kind is l9100:
    $Object.extension_direction is down
    $Object.height is $Object.height@first * 3 / 2
    $Object.color is 2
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
describes, held one object of kind `unknown`, `oc86db86eda32`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 3 training pairs and its test pair, with 4
instances. Every remaining pair, instance, snapshot, and rule is unchanged byte
for byte, and [`dataset.pdf`](../dataset.pdf) was regenerated. The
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
`o7868bfbcdc17 is Object(grid=[[0, 1, 0], [1, 1, 0], [0, 1, 0], [0, 1, 1], [0, 1, 0], [1, 1, 0]], kind=l9100, x=0, y=0, width=3, height=6, orientation=0, volume=9, color=1, period=4)`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 4 implementations gained `grid`, and every snapshot replays
with the added `grid` and no other change.
Its grids need no change to the [dataset grammar](../arc.ebnf), which now
allows a list literal with one item for other datasets' one-row and
one-column grids.
No solver run has measured the change, so its difference is unknown, not
zero.

### Validation rule

On 2-Dec-2026, at the user's request ("Add validation rule and if fails throw
error in each dataset, but try to make it more declarative"), the declarations
open with a validation rule, which throws when an object, whatever its kind,
breaks the assumption that the rules make:

```nuc
if any cell in $Object.grid.flat(): cell not in [0, $Object.color@first]:
    throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color@first}}'
```

It holds every pattern to its own color: each cell of its grid is `0`, a cell
of its box that the pattern does not cover, or its `color`. The rule below
recolors the whole pattern to 2, which keeps its shape only when every cell is
the pattern's. A pattern whose grid holds another color, because it merges two
objects or its `color` names the wrong one, runs the body,
`throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color@first}}'`,
and stops the run. It reads the input color with `@first`, because that rule
recolors the pattern to 2, and the live color would no longer match the grid.
Every pattern of the dataset holds only its own color, so the rule throws for
none of them, and every snapshot is unchanged. An offline replay with the rule
in place reproduced all 4 stored output states. The first training
implementation with `color=5` stops the program with
`Object grid [[0,1,0],[1,1,0],[0,1,0],[0,1,1],[0,1,0],[1,1,0]] contains a color other than 5`,
along with the line and column of that implementation. The rule also held when
every object of every pair was moved one cell right and down and turned a
quarter turn, as synthesis does, and encoded from its own cells. For it, the
[dataset grammar](../arc.ebnf) gained the membership test `not in` and messages
with several interpolations. The message and the class default `'default'` are
the dataset's only quotes; its spaces and braces leave no bare-word spelling,
so no quote-free NUC was started. [`dataset.pdf`](../dataset.pdf) was
regenerated. No solver run has measured this version, so its difference is
unknown, not zero.

On 22-Dec-2026, validation changed to require a positive period no greater
than the input height. The error names the pattern by ID, not its grid.
Offline replay preserved the known input-volume value in all four outputs.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rule was removed:

```nuc
if $Object.period < 1 or $Object.period > $Object.height@first:
    throw 'Pattern {{$Object.id}} must have a positive period within its input height'
```

No rule depends on it. The rules extend the pattern to three halves of its
height and recolor it, and none of them reads `period`, so a bound on that
property guards nothing the transformation computes. The declarations now open
with the first transformation rule, and the class default `'default'` is the
dataset's only quote. No other rule, implementation, mask or stored state
changed: an offline replay without the rule reproduced the stored input and
output states of all 4 instances. The [dataset grammar](../arc.ebnf) is
unchanged, because every form in it still has a dataset that uses it, and
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

## Runs

| Date | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 4-Nov-2026 10:18 UTC | 1, one point per nonzero cell | Accepted `a4d4c4a` | 2 | 2 | 7m 43.4s |
| 4-Nov-2026 12:30 UTC | 2, one whole pattern per pair | Accepted `a4d4c4a` | 0 | 0 | 1m 30.5s |

Each run was `bun start 017c7c7b` from `arc/`, run once by its own
`/arc-purposal` invocation with a 30-minute limit and `NUCLEOID_EXECUTABLE`
unset. Both used the primary checkout's debug runtime (`nucleoid 1.0.0`),
which `cargo build` had built at accepted `a4d4c4a` (NUC 78). That binary
produced both versions' snapshots, and its hash and the dataset's were the
same before and after each run. The exit status is the difference score, and
neither run's log records an error. Elapsed is the solver's own report.
Version 3 has not been run: no `/arc-purposal` invocation has run it, so its
difference is unknown, not zero.

A solver log for this puzzle, dated 4-Nov-2026 08:47 UTC, predates both
invocations and the dataset. It is not recorded here: its command, runtime,
and result are unknown, so the difference before this dataset is unknown, not
zero. The puzzle has not been in an **ARC puzzle report** workflow run.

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
  discards `puzzle_id`. Both runs' prompts therefore held this puzzle's
  annotated test pair: its expected output and, in version 2, the test
  instance's implementation with its `period`. Version 2's exact match does
  not show that the rules were inferred from the training pairs or that the
  period was measured on the test pattern. Version 3 carries the same test
  implementation, so a run of it would too.
- **The period is an input property.** Since version 2, the rules no longer
  derive the period; the model supplies it for the test instance. Deriving it
  declaratively from one instance per pair would need a list property the
  user approves, such as the pattern's rows; version 1 shows the derivation
  over point instances. The worker notes, untested, that accepted Nucleoid has
  no `range` builtin and that list callbacks receive only the item
  ([NUC 61](../../docs/nuc-0061.md)), so deriving `period` and `height` from a
  rows list would probably need a language feature. Decide whether the
  trade-off stands.
- **`extension_direction`.** The worker found one more candidate under the
  new requirement: with `y` unchanged while `height` grows, the output state
  already implies growth downward, and `l8384` named rows repeating down until
  27-Nov-2026, when the pattern began to keep its input kind `l9100`. Its
  comment is the only explicit statement that the top row stays in place, and
  `dataset.line.json` uses the same property, so the worker suggests keeping
  it. Decide.
- **Messages are not JSON-only.** `src/lib/llm.ts`, `src/analyzer.ts`, and
  `src/visualizer.ts` wrap JSON in text labels such as `few_shot:`,
  `train_dataset:`, and `input_x:`, while the ARC instructions require every
  message to parse as one JSON document. Suggested, not applied: build each
  message with `JSON.stringify` of one data object.
- **Comments in declarations.** Resolved on 6-Nov-2026: the user decided that
  natural-language `#` comments may reach the model only as part of
  `declarations`, and the ARC instructions now say so. Datasets with and
  without such comments both follow them, so nothing needs to change. On
  7-Nov-2026 the user also allowed them in `implementation`, and each
  implementation in this dataset now opens with comment lines that describe
  its object.
- **README text.** `arc/README.md`'s shared sentence that `EXACT` outputs
  keep the input matrix's dimensions does not hold for this dataset, whose
  6 by 3 inputs grow to 9 by 3 outputs; its paragraph explains the growth.
  The README also still describes `dataset.0d3d703e.json` and
  `dataset.27a28665.json`, which do not exist; `dataset.44f52bb0.json`
  arrived with commit `bca5ff6`.
- **Canvas height, resolved for this dataset.** Version 1's `canvas_height`
  needed the test canvas's height, which `value()` in `src/visualizer.ts`
  does not send. Versions 2 and 3 measure `height` on the pattern's own box,
  so this dataset no longer depends on it. The suggestion to pass the test
  input's row and column counts to `visualizer.value` is superseded: since
  4-Nov-2026 every `nucleoid.run` call declares `canvas_width` and
  `canvas_height` at the start of its program, and the `d037b0a7`,
  `6150a2bd`, and `44f52bb0` datasets read them there.
- **Run version 3.** Measuring it takes a new `/arc-purposal 017c7c7b`
  invocation, which authorizes its one run.
- **Committed.** `a5a793d` committed the dataset, its README paragraph, the
  workflow entry, and this record. The solver's default puzzle in
  `src/app.ts` is no longer this puzzle: commit `bca5ff6`, made after both
  runs, set it to `44f52bb0`, and the pull that brought it in kept that later
  value.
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
- **The version without a validation rule is unmeasured.** No solver run
  measured the 2-Dec-2026 version with its validation rule, and none has
  measured the 22-Dec-2026 version without it, so whether either changes
  this puzzle's result is unknown.
  - Since 22-Dec-2026 thirteen of the 34 datasets have a validation rule, not
    this one, and the others have none, so a run's few-shot context shows one
    only where a transformation depends on an assumption, and the model may
    write its own. The solver catches a thrown error in learning and
    prediction, where the attempt fails and retries, and in synthesis, where
    it does not retry: a rule that a moved and turned copy breaks, for example
    because the model encodes the copy inconsistently, drops that synthesized
    pair, and synthesis continues with the next one.
