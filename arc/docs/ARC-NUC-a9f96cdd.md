# ARC-NUC-a9f96cdd -- Point Turned Into Four Colored Corners

Progress record for ARC training puzzle `a9f96cdd`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/a9f96cdd.json`](../data/training/a9f96cdd.json) |
| Instruction dataset | [`dataset.a9f96cdd.json`](../dataset/dataset.a9f96cdd.json): the puzzle's 4 original training pairs and its test pair, 5 point instances, 1 in each pair; committed with this record; shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; since 27-Nov-2026 no rule changes `kind`, so every output keeps its input kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the class-level `@first` anchor of [NUC 55](../../docs/nuc-0055.md), built on the state versions of [NUC 53](../../docs/nuc-0053.md), and the `min of` and `max of` noun queries of [NUC 75](../../docs/nuc-0075.md) over the extremes of [NUC 69](../../docs/nuc-0069.md) |
| Solver changes | None; the JSON-only message question carried over from earlier records stays open; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 1 local run on 6-Nov-2026: exit 1, a failed run, `OPENROUTER_API_KEY is required` before the first model request; difference unknown; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a 3 by 5 canvas of zero cells holding a single point
of color 2. The output keeps the canvas, turns the point's own cell to 0, and
colors its four diagonal neighbors, the corners of the 3 by 3 box centered on
it, each in a color of its own: 3 at the top left, 6 at the top right, 8 at
the bottom left, and 7 at the bottom right. Corners that would fall outside
the canvas are cut off. All four remain in the first and fourth training
pairs, whose points lie inside the canvas; only the top-left corner remains in
the second, whose point sits in the canvas's bottom-right corner; and only the
two bottom corners remain in the third, whose point sits on the top row. The
output keeps the input's 3 by 5 canvas, so the dataset is `EXACT`; `FIT` would
crop each output to its corners, such as the single cell of the second
training output.

`/arc-purposal` chose this puzzle by default: among the 378 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset, its largest
training matrix has the fewest cells, 15, with 120 cells in all its training
matrices. The next, `8be77c9e` and `c9e6f938`, have 18 and 81.

## Gestalt overview

- **Whole grid.** A 3 by 5 canvas of zero cells with one point of color 2;
  the output is the same canvas with the point gone and up to four colored
  cells on its diagonals.
- **Figures.** The single point is what is seen first. The output reads as
  one figure, an X of four colored corners around an empty center, or the
  part of it that fits on the canvas.
- **Relations.** The corners sit one step from the point on each of its four
  diagonals, each corner's color fixed by its place: 3 and 6 above, 8 and 7
  below. The canvas edges cut off the corners beyond them.
- **Change.** The point opens into the ring of its four diagonal corners, its
  own cell turns 0, and the canvas clips the ring.
- **World model.** One object per point, the figure seen first, which
  becomes the ring of its remaining corners. No corner is an object of its
  own, because none exists in the input and each one's position and color
  follow from the point and the canvas, so nothing finer was needed. The
  worker set aside clamping the 3 by 3 box to the canvas: the third training
  point lies on the top row, so the clamped box would start on that row,
  which holds no corner, while the remaining corners lie only in the row
  below.

## Dataset

The single dataset holds the four original training pairs in source order,
followed at the same level by the puzzle's test pair, which the same rules
annotate. Each object is one point: an instance of
`Obj(x, y, width, height, orientation)` with only the standard entries,
1 wide and 1 tall, tagged `l7544`, the single point of
`dataset.0ca9ddb6.json`, `dataset.d037b0a7.json`, and `dataset.a85d4709.json`.
The class takes no descriptive property: every point has color 2, which the
rules never read. Six unconditional class-level rules turn every point into
its figure:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int):
$Obj.tag = 'l2898'
$Obj.corner_colors = [[3, 6], [8, 7]]
$Obj.x = min of [$Obj.x@first - 1, $Obj.x@first + 1].filter(column => column >= 0 and column < canvas_width)
$Obj.y = min of [$Obj.y@first - 1, $Obj.y@first + 1].filter(row => row >= 0 and row < canvas_height)
$Obj.width = max of [$Obj.x@first - 1, $Obj.x@first + 1].filter(column => column >= 0 and column < canvas_width) - $Obj.x + 1
$Obj.height = max of [$Obj.y@first - 1, $Obj.y@first + 1].filter(row => row >= 0 and row < canvas_height) - $Obj.y + 1
```

`l2898`, a new tag, is the four corners of a 3 by 3 box around its empty
center, in the colors of `corner_colors`, unlike `l2404`, the diagonal cross
of `dataset.0ca9ddb6.json` and `dataset.27a28665.json`, which keeps its
center. `corner_colors` lists the corners' colors as they lie around the
point, the top row's left and right corners first and then the bottom row's,
and is the only property the rules create. The other four rules move the box
onto the remaining corners: the higher-order `filter` keeps the two corner
columns, one left and one right of the point, and the two corner rows, one
above and one below it, that lie on the canvas, reading the solver's
`canvas_width` and `canvas_height`, and `min of` and `max of` take the ends of
what it keeps. `x` and `y` become the leftmost column and topmost row kept,
and `width` and `height` run from there to the rightmost and bottommost,
anchored to the point's input column and row with `@first` because the rules
move `x` and `y`. Each figure depends only on its own point and the canvas,
and every pair holds one point, so no population operation appears.
Orientation stays 0: the point is symmetric and the figure is not turned, so
`corner_colors`, not `orientation`, records where each color goes. The rules
give the same states in reverse order and when they are declared after the
instances. The declarations carry no `#` comments. The
[README](../README.md#instruction-datasets) describes the dataset in full.

Each rule of an axis writes the filtered list out rather than storing it,
because the stored form is circular in the accepted runtime: the worker's
program with `$Obj.columns` holding the filtered columns and
`$Obj.x = min of $Obj.columns` raises `TypeError: Circular Dependency` at that
rule, and the caller reproduced the error at `cd7bd18`. The arc-dataset
profile takes a declarative formulation that works over a shorter spelling
that does not, so the dataset requests no enhancement; the open items keep
the error.

The caller checked the handoff against the declarative, higher-order, and
gestalt requirements and the user's ARC conventions, found that it met them,
and sent nothing back. It reran the worker's offline check on the accepted
runtime, and all 21 checks passed:

- the file parses and keeps the other datasets' layout and key order;
- the pairs and their grids equal the originals, in order;
- every mask keeps its full 3 by 5 canvas, and the masks merge back into
  each grid;
- the 238 instance names across all datasets are unique;
- every input and output snapshot reruns byte for byte, also with the rules
  declared after the instances and in reverse order;
- the rules reproduce every pair's output, and the solver's own crop, place,
  and merge steps with `EXACT` reproduce each output grid;
- `document()` includes the file among the 26 JSON instruction datasets, in
  filename order, and `document('a9f96cdd', true)` keeps the four genesis
  datasets and this one.

The worker wrote the dataset, its README paragraph, and the puzzle's entry
in the **ARC puzzle report** workflow's list, its 23rd puzzle, which leaves
the job's 170-minute timeout sufficient. The caller made the puzzle the
solver's default in `src/app.ts`, in place of `e9afcf9a`, before the run.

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
confirmed: each point is 0, and so is its output, the cells around it. Only
the comment line changed, so the class, the rules, the grids, masks,
positions, instance names, implementations, and snapshots are as before, and
the gestalt overview above still holds.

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
colors as letters ranked by count: 2 as `A`, 3 as `B`, 8 as `C`, 7 as `D`, and
6 as `E`. Mapping the letters back reproduces the puzzle's pairs cell for
cell.

The pair grids, both instance masks, the implementations, and the snapshots
use those letters, and the class and rules name the same colors by letter.
Only the color literals changed, and the changed declarations now read:

```nuc
$Obj.corner_colors = [['B', 'E'], ['C', 'D']]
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
class Obj(x: int, y: int, width: int, height: int, orientation: int):
    this.x is x
    this.y is y
    this.width is width
    this.height is height
    this.orientation is orientation
    this.tag is l7544

$Obj.tag is l2898

$Obj.corner_colors is [['B', 'E'], ['C', 'D']]

$Obj.x is min of [$Obj.x@first - 1, $Obj.x@first + 1].filter(column => column >= 0 and column < canvas_width)

$Obj.y is min of [$Obj.y@first - 1, $Obj.y@first + 1].filter(row => row >= 0 and row < canvas_height)

$Obj.width is max of [$Obj.x@first - 1, $Obj.x@first + 1].filter(column => column >= 0 and column < canvas_width) - $Obj.x + 1

$Obj.height is max of [$Obj.y@first - 1, $Obj.y@first + 1].filter(row => row >= 0 and row < canvas_height) - $Obj.y + 1
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines any of `l7544` and `l2898`, so those words
read as their own text. A string inside a larger value keeps its quotes, as in
`$Obj.corner_colors is [['B', 'E'], ['C', 'D']]`, because a word must be the
whole value. Implementations construct their instances with `is` as well, as
in `objed6a3fa35475 is Obj(x=1, y=1, width=1, height=1, orientation=0)`. Only
the spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `objed6a3fa35475 is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
5 input and 5 output snapshots of the 5 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number again, as the puzzle's pairs hold it,
turning `A` back into 2, `B` into 3, `C` into 8, `D` into 7, and `E` into 6.
The pair grids, both instance masks, and the snapshots hold numbers. The
changed declarations now read:

```nuc
$Obj.corner_colors is [[3, 6], [8, 7]]
```

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 5 input and 5 output snapshots of the 5 pairs replay, each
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int):
objed6a3fa35475 is Obj(x=1, y=1, width=1, height=1, orientation=0, volume=1)
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 5 input and 5 output snapshots of the 5 pairs replay, each
equal to its previous snapshot with `volume` added. The grids, masks,
positions, and instance names are unchanged, and every form the dataset uses
was already in the [dataset grammar](../arc.ebnf). No NUC was requested,
so no proposal strategy was selected and strategy learning did not apply. No
solver run has measured this version, so its difference is unknown, not zero.

### Optional tag

On 22-Nov-2026, at the user's request, the class takes its tag as an optional
constructor parameter right after `volume`. Its default is the initial tag
that `this.tag is l7544` used to set, and the constructor stores it with
`this.tag is tag`:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l7544'):
```

No implementation passes `tag`, so every instance takes the default and its
input state still has the tag `l7544`. Offline, with the accepted runtime at
`82fd893` (last runtime change `28eb973`), all 5 input and 5 output snapshots
of the 5 pairs replay unchanged, and the declarations, implementations, grids,
masks, and instance names are unchanged. The [dataset grammar](../arc.ebnf)
now derives the default. The default keeps its quotes: accepted Nucleoid takes
only a literal as a parameter default and rejects the bare `tag: str = l7544`
with `SyntaxError`, so a quote-free spelling would need a NUC.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind instead of tag

On 24-Nov-2026, at the user's request, the property that names the object's
geometry is called `kind` instead of `tag`. It acts as a child class that the
rules assign declaratively, since Nucleoid never converts an instance to
another class. The class takes `kind: str = 'l7544'` and stores it with
`this.kind is kind`, and its rules move instances to the kind `l2898` with
`$Obj.kind is`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 5 input and 5 output snapshots of the 5 pairs replay unchanged
apart from that key, and the old and new datasets replay alike. The dataset
differs from the old one only in its 14 uses of the name, byte for byte.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind guards and unknown use case

On 27-Nov-2026, at the user's request, every instruction dataset took the
pattern of `dataset.27a28665.json`. The class default is now
`kind: str = 'default'`, which names no geometry, and every implementation
passes its object's kind, here `kind=l7544`, the old default. Every rule now
transforms only that kind:

```nuc
if $Obj.kind is l7544:
    $Obj.kind is l2898
    $Obj.corner_colors is [[3, 6], [8, 7]]
    $Obj.x is min of [$Obj.x@first - 1, $Obj.x@first + 1].filter(column => column >= 0 and column < canvas_width)
    $Obj.y is min of [$Obj.y@first - 1, $Obj.y@first + 1].filter(row => row >= 0 and row < canvas_height)
    $Obj.width is max of [$Obj.x@first - 1, $Obj.x@first + 1].filter(column => column >= 0 and column < canvas_width) - $Obj.x + 1
    $Obj.height is max of [$Obj.y@first - 1, $Obj.y@first + 1].filter(row => row >= 0 and row < canvas_height) - $Obj.y + 1
    $Obj.volume is [$Obj.x@first - 1, $Obj.x@first + 1].filter(column => column >= 0 and column < canvas_width).length * [$Obj.y@first - 1, $Obj.y@first + 1].filter(row => row >= 0 and row < canvas_height).length
```

At the user's request the guard reads the live kind, which gives the same states
although the rules change the kind. Rules that share a guard sit in one
`if` block, because a class-level `if` replaces an earlier one with the same
condition text. An object of any other kind, `unknown`, `default`, or an
invented one, matches no rule and keeps its input state, so the dataset needs no
rule of its own for it.

The statements of its block run in order: the width and height rules read the
new `x` and `y`.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 2 by 1 object of 2 cells in color 2 at x 1, y 1 on a 5 by 3 canvas, at
orientation 90, constructed as `obje0e432fab7e5 is Obj(x=1, y=1, width=2,
height=1, orientation=90, volume=2, kind=unknown)`. Its output state equals its
input state.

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
`objed6a3fa35475` is now `oed6a3fa35475`. Class references read `$Object`, and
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
`oed6a3fa35475 is Object(kind=l7544, x=1, y=1, width=1, height=1, orientation=0, volume=1)`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Kinds never change

On 27-Nov-2026, at the user's request, no rule changes `kind` any more. The
statement `$Object.kind is l2898` left the `if $Object.kind is l7544:` block, so
each point keeps its input kind, `l7544`, in its output state, and the guard
reads the live kind, which never changes. The rules now read:

```nuc
if $Object.kind is l7544:
    $Object.corner_colors is [[3, 6], [8, 7]]
    $Object.x is min of [$Object.x@first - 1, $Object.x@first + 1].filter(column => column >= 0 and column < canvas_width)
    $Object.y is min of [$Object.y@first - 1, $Object.y@first + 1].filter(row => row >= 0 and row < canvas_height)
    $Object.width is max of [$Object.x@first - 1, $Object.x@first + 1].filter(column => column >= 0 and column < canvas_width) - $Object.x + 1
    $Object.height is max of [$Object.y@first - 1, $Object.y@first + 1].filter(row => row >= 0 and row < canvas_height) - $Object.y + 1
    $Object.volume is [$Object.x@first - 1, $Object.x@first + 1].filter(column => column >= 0 and column < canvas_width).length * [$Object.y@first - 1, $Object.y@first + 1].filter(row => row >= 0 and row < canvas_height).length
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
describes, held one object of kind `unknown`, `oe0e432fab7e5`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 4 training pairs and its test pair, with 5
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
`oed6a3fa35475 is Object(grid=[[2]], kind=l7544, x=1, y=1, width=1, height=1, orientation=0, volume=1)`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 5 implementations gained `grid`, and every snapshot replays
with the added `grid` and no other change.
The [dataset grammar](../arc.ebnf) now allows a list literal with one
item, as in this dataset's `[[2]]`.
No solver run has measured the change, so its difference is unknown, not
zero.

### Validation rule

On 2-Dec-2026, at the user's request ("Add validation rule and if fails throw
error in each dataset, but try to make it more declarative"), the declarations
open with a validation rule, which throws when an object, whatever its kind,
breaks the assumption that the rules make:

```nuc
if $Object.grid.flat().length is not 1:
    throw 'Object grid {{$Object.grid}} is not one cell'
```

It holds every point to a single cell: the rules below place its four colored
corners one cell away from a 1 by 1 point. A grid of more cells runs the body,
`throw 'Object grid {{$Object.grid}} is not one cell'`, and stops the run.
Every point of the dataset is one color-2 cell, so the rule throws for none of
them, and every snapshot is unchanged. An offline replay with the rule in place
reproduced all 5 stored output states. The first training implementation with
`grid=[[2, 2]]` stops the program with `Object grid [[2,2]] is not one cell`,
along with the line and column of that implementation. The rule also held when
every object of every pair was moved one cell right and down and turned a
quarter turn, as synthesis does, and encoded from its own cells. The
[dataset grammar](../arc.ebnf) already derived it. The message and the class
default `'default'` are the dataset's only quotes; its spaces and braces leave
no bare-word spelling, so no quote-free NUC was started.
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

On 22-Dec-2026, validation changed to require input width, height and volume
of one before placing the corners. The exception names the point by ID
without inspecting its pixels.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rule was removed:

```nuc
if $Object.width@first is not 1 or ($Object.height@first is not 1 or $Object.volume@first is not 1):
    throw 'Object {{$Object.id}} must be a single point'
```

It only restated the kind. `l7544` names a single point, and the
transformation rule opens with that kind, so it never runs for a larger
object. Without a kind guard, the check also threw for an object of any other
kind, which the rules otherwise leave in its input state. The declarations now
open with the first transformation rule, and the class default `'default'` is
the dataset's only quote. No other rule, implementation, mask or stored state
changed: an offline replay without the rule reproduced the stored input and
output states of all 5 instances. The [dataset grammar](../arc.ebnf) is
unchanged, because every form in it still has a dataset that uses it, and
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

## Runs

| Date | Command | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 6-Nov-2026 12:22 UTC | `bun start a9f96cdd` | Accepted runtime at `cd7bd18` (last runtime change `7096171`), local | 1, a failed run | Unknown: `Error: OPENROUTER_API_KEY is required` before the first model request | 0.5s |

The run was `bun start a9f96cdd` from `arc/`, run once by `/arc-purposal`
with a 30-minute limit and `NUCLEOID_EXECUTABLE` unset, after
`bun install --frozen-lockfile` reported no changes and `bun run typecheck`
and `bun run lint` passed with the new default. It used the primary
checkout's debug runtime (`nucleoid 1.0.0`), current with `cargo build` at
`cd7bd18`, and the committed solver at `cd7bd18` with only its default puzzle
changed.

The solver stopped in its analysis stage, at the analyzer's first model
request, with `Error: OPENROUTER_API_KEY is required` from
`src/lib/openrouter.ts`, and exited with status 1 after 0.5 seconds by the
runner's clock, from 12:22:25.9 to 12:22:26.4 UTC. No OpenRouter key reached
the process: there is no `.env` in `arc/`, and the key was not set in the
invoking session's environment; the caller checked only whether they exist,
never their contents. The run therefore made no model request and produced no
prediction, so its difference from the expected output is unknown, not zero,
and it wrote no `logs/a9f96cdd.log.json`. The runtime's hash was the same
before and after the run, and no commit reached the primary checkout during
it. The invocation authorizes one run, so none was repeated. The puzzle
joined the **ARC puzzle report** workflow with this dataset, so no workflow
run is recorded yet.

None of these runs measured the orientation version of 6-Nov-2026: the user
chose offline verification for the batch, so its difference is unknown, not
zero.

## Open items

- **No scored run yet.** The only run failed before its first model request
  because no OpenRouter key was available locally. Measuring the puzzle needs
  `OPENROUTER_API_KEY` in `arc/.env` or the environment and a separately
  authorized `bun start a9f96cdd`, or a run of the **ARC puzzle report**
  workflow, which now lists the puzzle.
- **Stored filtered lists are circular.** On the accepted runtime at
  `cd7bd18`, a class rule that stores a list derived only from `@first`
  values, `$Obj.columns = [$Obj.x@first - 1, $Obj.x@first + 1].filter(column => column >= 0 and column < canvas_width)`,
  and a rule that reads it into the anchored property,
  `$Obj.x = min of $Obj.columns`, raise `TypeError: Circular Dependency` at
  the second rule, although every value the list reads is anchored to the
  input. This dataset writes the filter out in each rule instead. It joins
  the same-property population anchors that
  [ARC-NUC-e9afcf9a](ARC-NUC-e9afcf9a.md) records as circular. A later puzzle
  whose rules need the stored form can request a NUC through its own
  `/arc-dataset` handoff.
- **Block locals take the first instance's value.** On the same runtime,
  `class Box(side: int)` with `this.side = side`, the class-level block
  `{ doubled = $Box.side * 2; $Box.double = doubled }`, `a = Box(side=1)`, and
  `b = Box(side=5)` give `double` 2 for both instances, where `b`'s
  `$Box.side * 2` is 10. The specification's block cases, such as the one in
  which "retail is a local variable that is any purchase's price times 1.15",
  state a per-instance meaning but exercise one instance each. This dataset
  uses no block. The worker found it and the caller reproduced it; it is
  reported here for a Nucleoid fix or NUC, not applied.
- **Messages are not JSON-only.** Carried over from
  [ARC-NUC-e9afcf9a](ARC-NUC-e9afcf9a.md): since `f58e26a`, `src/lib/llm.ts`
  sends its system messages as JSON, but the user and assistant messages that
  `src/analyzer.ts` and `src/visualizer.ts` build still wrap JSON in text
  labels such as `train_dataset:`, `declarations:`, and `json_format:`, while
  the ARC instructions require every message to parse as one JSON document.
  Open question for the user: change those messages, or give the rule an
  exception for them. This dataset does not depend on it.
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
