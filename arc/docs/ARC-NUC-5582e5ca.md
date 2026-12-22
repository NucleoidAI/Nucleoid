# ARC-NUC-5582e5ca -- Majority Color Fill

Progress record for ARC training puzzle `5582e5ca`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/5582e5ca.json`](../data/training/5582e5ca.json) |
| Instruction dataset | [`dataset.5582e5ca.json`](../dataset/dataset.5582e5ca.json): the puzzle's 3 original training pairs and its test pair, one whole-block instance each (4 instances); the sixth version, which `3703f13` committed and `521aa3c` moved to the standard entries, replacing the fifth, which `99d8621` committed; shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; since 27-Nov-2026 no rule changes `kind`, so every output keeps its input kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested by `/arc-purposal`. The fifth version uses `mode()` from [NUC 75](../../docs/nuc-0075.md), which the user requested directly through `/nuc-proposal` after the fourth version; it was Accepted on the user-requested basis in `4c57af8`. The sixth version writes it `mode of $Obj.parts`, with the `of` operator that NUC 75 revision 2 added at the user's direct request, Accepted on the same basis in `4ad55da`. The fourth version used `max` from [NUC 69](../../docs/nuc-0069.md) |
| Solver changes | None; one suggested change awaits review, not applied; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 5 local runs, one for each of versions 1 to 5: 4 on 2-Nov-2026 and 1 on 3-Nov-2026, all exit 0; version 6 has not been run; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a 3 by 3 canvas of several colors, and the first one
also has a zero cell. The output keeps the canvas and fills all of it, the
zero cell included, with the input's most frequent nonzero color. In every
training pair that color has three cells and no other color ties it, and its
cells need not touch: the threes of color 9 and color 6 are scattered.

## Gestalt overview

- **Whole grid.** A 3 by 3 canvas of mixed colors, full but for one
  background cell in the first pair; the output is one solid color.
- **Figures.** One block per grid, its nonzero cells taken together. No
  single-color shape stands out: the most frequent color's cells are
  scattered in two of the three pairs.
- **Relations.** The colors compete by count, and one color has more cells
  than any other, three in every pair.
- **Change.** That color floods the whole canvas, the background cell
  included.
- **World model.** One object per pair, the whole block, with `parts`
  listing its colors as data; the fill is `mode of $Obj.parts`. Version 3's
  one point per nonzero cell was finer than the figure, and the user's hint
  for version 4 moved the model to the whole block.

## Dataset

The dataset holds the three original training pairs in source order, followed
by the original test pair at the same level. Each pair is one instance, the
whole block of nonzero cells: `Obj(x, y, orientation, parts)`, where `parts`
lists the block's nonzero cell colors in reading order, such as
`[4, 4, 8, 6, 4, 3, 6, 3]` in the first training pair. No count, histogram, or
fill color is an input. The rules derive the fill:

```nuc
$Obj.tag = 'l5236'
$Obj.fill_color = mode of $Obj.parts
```

`mode of $Obj.parts` means `$Obj.parts.mode()`. It returns the most frequent
item of `parts`, matching items as `distinct` does, so `fill_color` is the
color with the most cells. On a tie,
which no pair has, the value that occurs first in `parts` wins: the tied color
whose first cell comes first in reading order. The tag changes from `l9100`,
a single shape, to `l5236`, a rectangle that fills the canvas, and `x` and `y`
stay at the origin. The [README](../README.md#instruction-datasets) describes
the dataset in full.

On 3-Nov-2026 the fifth version replaced the fourth at the user's request.
Once NUC 75 made `mode()` accepted, the user approved restating the fill as
`$Obj.parts.mode()`. Only the declarations and the native output snapshots
changed: the helper properties `sorted_parts` and `part_counts` are gone.
Every pair grid, instance name, implementation, mask, input snapshot, and
`fill_color` is the same as in the fourth version.

Later on 3-Nov-2026 the sixth version replaced the fifth at the user's
request, after NUC 75 revision 2 added the `of` operator in `4ad55da`. It
writes the fill as `mode of $Obj.parts`, the noun form the user asked for.
Only that one declaration changed. Every pair grid, instance name,
implementation, mask, input snapshot, and output snapshot is the same as in
the fifth version.

### Versions

The dataset was written four times on 2-Nov-2026 and twice on 3-Nov-2026,
each version replacing the last. `e904938` committed the fourth, `99d8621`
the fifth, and `3703f13` the sixth.

| Version | Request | Instances | Rule for the fill color |
| --- | --- | --- | --- |
| 1 | Default puzzle of a continuous `/arc-purposal` run, no hint | One per nonzero color, with `color` and `cell_count`; each output mask is the whole filled canvas | `Obj.find(region => region.cell_count == Obj.max(other => other.cell_count)).color` |
| 2 | Hint "Redo, but consider whole is a single instance" | One whole-grid instance with nine inputs, `color_1_count` to `color_9_count` | `$Obj.color_counts.indexOf($Obj.color_counts.max()) + 1` |
| 3 | Hint "Is there better way?" | One point per nonzero cell, with only `color` | `Obj.count(other => other.color == $Obj.color)` ([NUC 73](../../docs/nuc-0073.md)), then `Obj.find` with `Obj.max` |
| 4 | Hint "how about putting parts in array like [4,4,8,6, 4, 3,6, 3] then find max out of it and instance actually whole block" | One whole-block instance with a flat `parts` list | A sorted run-length count: `sorted_parts` sorts a copy, `part_counts` takes each part's run length in it, and `fill_color` takes the part with the largest count |
| 5 | The user's approval, after NUC 75 was accepted, to restate version 4's rule with `mode()` | The same whole-block instances as version 4 | `$Obj.parts.mode()` ([NUC 75](../../docs/nuc-0075.md)) |
| 6 | "Go ahead update with "of" operator in dataset", after NUC 75 revision 2 was accepted | The same whole-block instances as version 5 | `mode of $Obj.parts` ([NUC 75](../../docs/nuc-0075.md) revision 2) |

Version 2 took the colors' counts as input, so its rule only had to pick the
largest. Version 3 derived every count from the population instead. Version 4
keeps one whole-block instance, as the user asked, and derives the counts from
its `parts`. It reads "find max out of it" as the part with the largest count:
the largest value itself is 8, 9, and 9, which fails the first and third
training pairs. Version 5 keeps version 4's instances and states the most
frequent part directly, with no helper properties. Version 6 only writes that
rule as a noun query with `of`.

### Gestalt review

On 5-Nov-2026 the dataset was checked against the gestalt requirement, which
`/arc-purposal` and the arc-dataset profile added on 4-Nov-2026, after this
dataset was written: start from the big picture, the figures each grid shows,
and go down to single cells only when that cannot express what the training
pairs show. The sixth version meets it. Each grid's nonzero cells form one
block, the whole block is the object, and `parts` lists its colors as data,
not as separate objects. The third version's one point per nonzero cell was
the pixel-level start that the requirement now rules out, and the user's hint
for the fourth version moved the model to the whole block. Nothing needs to
change.

### Standard entries

On 5-Nov-2026, at the user's request, every ARC dataset moved to the standard
object entries `x`, `y`, `width`, `height`, and `orientation`. `width` and
`height` are the column and row counts of the object's input bounding box. An
orientation change alone leaves them unchanged, and a rule changes them only
when the shape itself changes size, reading the input with `@first`. Every
implementation now passes the input box's `width` and `height` after `y`, and
the class and rules read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, parts: list):
$Obj.tag = 'l5236'
$Obj.fill_color = mode of $Obj.parts
```

No rule changed: the fill covers the same 3 by 3 block. The migration worker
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

This dataset's labels already followed the convention, as the labeller
confirmed: each block has no direction, so both states are 0. Only the comment
line changed, so the class, the rules, the grids, masks, positions, instance
names, implementations, and snapshots are as before, and the gestalt overview
above still holds.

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
colors as letters ranked by count: 8 as `A`, 6 as `B`, 4 as `C`, 9 as `D`, 3
as `E`, and 1 as `F`. Mapping the letters back reproduces the puzzle's pairs
cell for cell.

The pair grids, both instance masks, the implementations, and the snapshots
use those letters, and the class and rules name the same colors by letter.
Only the color literals changed, and the changed declarations now read:

```nuc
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, parts: list):
    this.x is x
    this.y is y
    this.width is width
    this.height is height
    this.orientation is orientation
    this.tag is l9100
    this.parts is parts

$Obj.tag is l5236

$Obj.fill_color is mode of $Obj.parts
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines any of `l9100` and `l5236`, so those words
read as their own text. Implementations construct their instances with `is` as
well, as in
`obja1b60a6c90dc is Obj(x=0, y=0, width=3, height=3, orientation=0, parts=['C', 'C', 'A', 'B', 'C', 'E', 'B', 'E'])`,
and keep their quoted keyword arguments, which are not assignments. Only the
spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `obja1b60a6c90dc is Obj(...)` reads as three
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
turning `A` back into 8, `B` into 6, `C` into 4, `D` into 9, `E` into 3, and
`F` into 1. The pair grids, both instance masks, the implementations' `parts`
arguments, and the snapshots hold numbers. The declarations name no color, so
they are unchanged.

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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, parts: list):
obja1b60a6c90dc is Obj(x=0, y=0, width=3, height=3, orientation=0, volume=8, parts=[4, 4, 8, 6, 4, 3, 6, 3])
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l9100', parts: list):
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
`this.kind is kind`, and its rules move instances to the kind `l5236` with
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
    $Obj.kind is l5236
    $Obj.fill_color is mode of $Obj.parts
    $Obj.volume is $Obj.width * $Obj.height
```

At the user's request the guard reads the live kind, which gives the same states
although the rules change the kind. Rules that share a guard sit in one
`if` block, because a class-level `if` replaces an earlier one with the same
condition text. An object of any other kind, `unknown`, `default`, or an
invented one, matches no rule and keeps its input state, so the dataset needs no
rule of its own for it.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 3 by 3 object of 5 cells in colors 3, 4, 6 and 8 at x 0, y 0 on a 3 by 3
canvas, at orientation 0, constructed as `obje40312ecead9 is Obj(x=0, y=0,
width=3, height=3, orientation=0, volume=5, kind=unknown, parts=[4, 6, 8, 6,
3])`. Its output state equals its input state.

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
`obja1b60a6c90dc` is now `oa1b60a6c90dc`. Class references read `$Object`, and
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
`oa1b60a6c90dc is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=8, parts=[4, 4, 8, 6, 4, 3, 6, 3])`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Kinds never change

On 27-Nov-2026, at the user's request, no rule changes `kind` any more. The
statement `$Object.kind is l5236` left the `if $Object.kind is l9100:` block, so
each block keeps its input kind, `l9100`, in its output state, and the guard
reads the live kind, which never changes. The rules now read:

```nuc
if $Object.kind is l9100:
    $Object.fill_color is mode of $Object.parts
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
describes, held one object of kind `unknown`, `oe40312ecead9`; no rule names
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
`oa1b60a6c90dc is Object(grid=[[4, 4, 8], [6, 4, 3], [6, 3, 0]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=8, parts=[4, 4, 8, 6, 4, 3, 6, 3])`.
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
if $Object.parts is not [cell for cell in $Object.grid.flat() if cell is not 0]:
    throw 'Object parts {{$Object.parts}} are not the nonzero cells of grid {{$Object.grid}}'
```

It holds every block's `parts`, the list that its mode rule reads, to the
nonzero cells of its grid in reading order: the list comprehension of
[NUC 92](../../docs/nuc-0092.md) builds that list from the grid, and `is not`
compares the two lists by their contents. A block whose `parts` leave out, add,
or reorder a cell runs the body,
`throw 'Object parts {{$Object.parts}} are not the nonzero cells of grid {{$Object.grid}}'`,
and stops the run. Every block of the dataset lists its eight or nine nonzero
cells, so the rule throws for none of them, and every snapshot is unchanged. An
offline replay with the rule in place reproduced all 4 stored output states.
The first training implementation with a `0` added to its `parts` stops the
program with
`Object parts [4,4,8,6,4,3,6,3,0] are not the nonzero cells of grid [[4,4,8],[6,4,3],[6,3,0]]`,
along with the line and column of that implementation. The rule also held when
every object of every pair was moved one cell right and down and turned a
quarter turn, as synthesis does, and encoded from its own cells. For it, the
[dataset grammar](../arc.ebnf) gained the list comprehension, which reserves
`for`, and messages with several interpolations. The message and the class
default `'default'` are the dataset's only quotes; its spaces and braces leave
no bare-word spelling, so no quote-free NUC was started.
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

On 22-Dec-2026, validation changed to require a nonempty `parts` list
matching the volume before the fill. The exception identifies the block
by ID without inspecting its pixels.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the rule kept only the half that can
fail:

```nuc
if $Object.parts.length is not $Object.volume@first:
    throw 'Object {{$Object.id}} must have one part per input cell'
```

The dropped half, `$Object.volume@first < 1`, could never fail: the solver
measures an object's volume from its cells, and an object has at least one.
The kept half is logical, because the fill color is the mode of `parts`, a
list that the model writes and the solver cannot measure as it measures
`volume`: a list with a part too few or too many could change the most
frequent color without any error. The message now names what is required. No
other rule, implementation, mask or stored state changed: an offline replay
reproduced the stored input and output states of all 4 instances, a block of
volume 8 with seven parts threw the new message with its ID, and the rule held
again for every object of every pair moved one cell right and down and turned
a quarter turn, as synthesis does. The [dataset grammar](../arc.ebnf) is
unchanged, because every form in it still has a dataset that uses it, and
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

## Runs

| Date | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 2-Nov-2026 13:49 UTC | 1, per-color regions | Accepted `bd27ded` | 0 | 0 | 3m 47.7s |
| 2-Nov-2026 15:56 UTC | 2, whole grid with color counts | Accepted `13944b9` | 0 | 0 | 2m 42.7s |
| 2-Nov-2026 16:32 UTC | 3, one point per cell | Accepted `13944b9` | 0 | 0 | 8m 42.8s |
| 2-Nov-2026 18:05 UTC | 4, whole block with `parts` | Accepted `0ceace0` | 0 | 0 | 2m 23.7s |
| 3-Nov-2026 05:40 UTC | 5, whole block with `mode()` | Accepted `4c57af8` | 0 | 0 | 1m 12.2s |

Each run was `bun start 5582e5ca` from `arc/`, run once by `/arc-purposal`
with the primary checkout's debug runtime at that revision and a 30-minute
limit. `13944b9` and `0ceace0` have the same runtime sources, and `4c57af8`
adds NUC 75's `mode()`. Elapsed is the solver's own report. The puzzle has not been in an **ARC puzzle report**
workflow run.

Version 6 has no solver run. Its rule needs a runtime at `4ad55da` or later,
which parses `of`, so the primary checkout's debug runtime was rebuilt at
`4ad55da`. An offline check with that runtime reproduced every input and
output snapshot of the four pairs, the same as the fifth version's rule
gives. This was a manual check, not a live-model result.

None of these runs measured the orientation version of 6-Nov-2026: the user
chose offline verification for the batch, so its difference is unknown, not
zero.

## Open items

- **Every run saw the answer.** Resolved on 6-Nov-2026: the user decided this
  is intended, because the datasets are being prepared as few-shot examples
  and runs at this stage are not yet held-out tests. The ARC instructions now
  say so, and the suggested change to keep the running puzzle's test pairs out
  of `document(puzzle_id)` is withdrawn. `src/dataset/dataset.ts` ignores
  `puzzle_id` and sends every JSON dataset as few-shot context, so each run's
  prompt held this puzzle's annotated test pair, expected output included.
  These exact matches do not show that the rule was inferred from the training
  pairs. This still held for the fifth run: `document()` still discards
  `puzzle_id`. Also, while overwriting, the dataset worker read the fourth
  version, which already held the annotated test pair; it fixed the fifth
  version's rules from the training pairs and the hint before it extracted the
  test pair.
- **Messages are not JSON-only.** `src/lib/llm.ts`, `src/analyzer.ts`, and
  `src/visualizer.ts` wrap JSON in text labels such as `few_shot:` and
  `train_dataset:`, while the ARC instructions require every message to parse
  as one JSON document. Suggested, not applied: build each message with
  `JSON.stringify` of one data object.
- **A callback cannot read an enclosing callback's parameter.** Resolved for
  this puzzle since version 5, which states the count with `mode()` from
  [NUC 75](../../docs/nuc-0075.md); version 6 writes it `mode of $Obj.parts`.
  The limit itself remains at `4ad55da`:
  `parts.map(part => parts.count(other => other == part))` still fails with
  `ReferenceError: part is not defined`, so other per-item counts still need
  helper rules. No NUC for capturing outer parameters has been proposed.
- **Version 6 is unscored.** The next `/arc-purposal 5582e5ca` run would score
  it once.
- **Committed.** `3703f13` committed version 6, its README sentence, and this
  record's update. `99d8621` committed version 5 with its README
  paragraph and this record's previous update. `e904938` committed version 4
  with its paragraph and its `.github/workflows/arc.yml` entry.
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
