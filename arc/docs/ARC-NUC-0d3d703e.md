# ARC-NUC-0d3d703e -- Paired Color Swap

Progress record for ARC training puzzle `0d3d703e`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/0d3d703e.json`](../data/training/0d3d703e.json) |
| Instruction dataset | [`dataset.0d3d703e.json`](../dataset/dataset.0d3d703e.json): the puzzle's 4 original training pairs and its test pair, 15 stripe instances, three per pair; committed in `ebd026c`; partner test respelled with `is not` on 6-Nov-2026; shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026; since later that day, at the user's request, one synthesized use case of kind `unknown`, a stripe of color 7, which no pair shows, follows the last pair, so the dataset holds 16 stripe instances; at the user's request that object is not drawn: `if $Object.kind is unknown:` gives it `volume` 0, so the use case's output is empty |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected; the rule uses the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), the list `includes` that [NUC 61](../../docs/nuc-0061.md) specifies, and the accepted `is not` of [NUC 86](../../docs/nuc-0086.md) |
| Solver changes | None; suggested changes await review, not applied; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 1 local run on 4-Nov-2026, exit 0; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a 3 by 3 canvas of three vertical stripes, each one
column wide and three rows tall and each of its own color, so no cell is zero.
The output keeps every stripe in place and replaces its color with a partner
color. The colors form four pairs, 1 and 5, 2 and 6, 3 and 4, and 8 and 9,
whose two colors trade places, and the training pairs show every pair in both
directions: 3, 1, 2 become 4, 5, 6; 2, 3, 8 become 6, 4, 9; 5, 8, 6 become
1, 9, 2; and 9, 4, 2 become 8, 3, 6. Colors 0 and 7 do not appear in the
training pairs. The partners
differ by 4, 4, 1, and 1, so no arithmetic relates them, and colors are
categorical anyway. The output keeps the input's canvas, so the dataset is
`EXACT`.

`/arc-purposal` chose this puzzle by default: among the training puzzles other
than the genesis puzzle `3aa6fb7a` and those with a dataset, its largest
training matrix has the fewest cells, 9, with 72 cells in all its training
matrices. Seven other puzzles tie on both measures, and `0d3d703e` has the
lowest ID among them.

## Gestalt overview

- **Whole grid.** A 3 by 3 canvas of three solid vertical stripes, each one
  column of its own color, with no background cell.
- **Figures.** The three stripes, seen as columns rather than cells.
- **Relations.** No stripe depends on its neighbors. Each stripe's color has
  one partner in four fixed pairs: 1 and 5, 2 and 6, 3 and 4, and 8 and 9.
- **Change.** The grid keeps every stripe in place and gives each stripe its
  partner color.
- **World model.** One object per stripe, the figures seen first. The whole
  grid as one object holding a list of its stripe colors would be one level
  coarser, but accepted Nucleoid cannot run that form, and the stripe model
  is the simpler one.

## Dataset

The dataset holds the four original training pairs in source order, followed
at the same level by the puzzle's test pair, which the same rule annotates.
Every stripe is one instance of `Obj(x, y, orientation, color)`, a vertical
bar tagged `l6953` in both states, as in `dataset.d037b0a7.json` and
`dataset.9af7a82c.json`. One unconditional class-level rule gives every stripe
the other color of its pair:

```nuc
$Obj.color = [[1, 5], [2, 6], [3, 4], [8, 9]].find(pair => pair.includes($Obj.color@first)).find(partner => partner != $Obj.color@first)
```

The list states each pair once: the first `find` selects the pair that
includes the stripe's input color, and the second takes that pair's other
color. A dictionary from every color to its partner also runs, but it states
each pair twice. The two callbacks are chained rather than nested, so each
reads only its own parameter and the stripe, and the `@first` anchors read the
input color because the rule rewrites `color` itself. The rule creates no
property and leaves `x`, `y`, `orientation`, and the tag unchanged, so input
and output states share the same keys. The declarations carry `#` comments,
as the other datasets do. The [README](../README.md#instruction-datasets)
describes the dataset in full.

The worker started from the big picture: each grid is three stripes side by
side, the figures seen first, and the whole grid changes only their colors. It
also tried one level coarser, the whole grid as one object holding a list of
its stripe colors. Accepted Nucleoid cannot run that form, because the lookup
nested inside `map` raises `ReferenceError: color is not defined`: a nested
callback cannot read its enclosing callback's parameter. The stripe model is
also the simpler one, so no finer model was needed and no enhancement was
requested. The worker fixed the rule from the training pairs and confirmed it
reproduces all four training outputs before reading the test pair; the test
pair was then reproduced without any change. The caller checked the handoff
against the declarative, higher-order, and gestalt requirements and sent
nothing back. No hint was given.

The arc-dataset worker wrote the dataset, its README paragraph, and the
puzzle's entry in the **ARC puzzle report** workflow's list, and the caller
made the puzzle the solver's default in `src/app.ts` before the run. All four
changes stayed uncommitted, as `/arc-purposal` requires, until `ebd026c`, made
outside the invocation during the run, committed and pushed them. Its dataset
is byte-identical to the one the run used. The README paragraph replaced a
stale paragraph from an earlier session that described a
`dataset.0d3d703e.json` never committed; the worker was told not to read it
and replaced it by script.

### Standard entries

On 5-Nov-2026, at the user's request, every ARC dataset moved to the standard
object entries `x`, `y`, `width`, `height`, and `orientation`. `width` and
`height` are the column and row counts of the object's input bounding box. An
orientation change alone leaves them unchanged, and a rule changes them only
when the shape itself changes size, reading the input with `@first`. Every
implementation now passes the input box's `width` and `height` after `y`, and
the class and rules read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: int):
$Obj.color = [[1, 5], [2, 6], [3, 4], [8, 9]].find(pair => pair.includes($Obj.color@first)).find(partner => partner != $Obj.color@first)
```

No rule changed: the color swap leaves every stripe 1 column by 3 rows. The
migration worker regenerated every snapshot with the accepted runtime at
`491512d`, and the caller replayed every pair offline against the unchanged
grids, masks, positions and instance names. No solver run has measured this
version yet.

### Is comparisons

On 6-Nov-2026 the user asked `/arc-purposal` to apply
[NUC 86](../../docs/nuc-0086.md) to the existing datasets where it fits. The
second `find` now takes the partner with `is not`, NUC 86's spelling of `!=`:

```nuc
$Obj.color = [[1, 5], [2, 6], [3, 4], [8, 9]].find(pair => pair.includes($Obj.color@first)).find(partner => partner is not $Obj.color@first)
```

`is not` compares exactly as `!=` does, with the same loose equality and
precedence. The callback is a call argument, one of the enclosed positions
where NUC 86 reads `is` as an operator, and its right operand,
`$Obj.color@first`, is an anchored property rather than a bare word, so it
reads as it did with `!=`. Only that comparison changed. The class, the pair
list, the grids, masks, positions, instance names, implementations, and
snapshots are as before, and the world model keeps its level, so the gestalt
overview above still holds. Replaying the rule now needs a runtime at
`7096171`, the NUC 86 commit, or later. No NUC was requested, so no proposal
strategy was selected and strategy learning did not apply.

The arc-dataset worker respelled the comparison in an external staging
directory and regenerated all 30 input and output snapshots with the accepted
runtime at `34d0b19`, which includes NUC 86; each is byte-identical to the
previous version's. The caller's own offline check passed all 44 of its checks
on the staged file and again after integration: the file equals the previous
one with only `!=` respelled, its pairs are unchanged, no `==` or `!=` is
left in its declarations, every snapshot replays on that runtime, and the
instance names stay unique across all datasets. `document()` loads it with
the other 28 datasets. At the user's choice, no solver run has measured this
version.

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
confirmed: each vertical stripe is a line without a head along the vertical
axis, 0 in both states. Only the comment line changed, so the class, the
rules, the grids, masks, positions, instance names, implementations, and
snapshots are as before, and the gestalt overview above still holds.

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
colors as letters ranked by count: 3 as `A`, 2 as `B`, 4 as `C`, 6 as `D`, 8
as `E`, 9 as `F`, 1 as `G`, and 5 as `H`. Mapping the letters back reproduces
the puzzle's pairs cell for cell.

The pair grids, both instance masks, the implementations, and the snapshots
use those letters, and the class and rules name the same colors by letter.
Only the color literals changed, and the changed declarations now read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: str):
$Obj.color = [['G', 'H'], ['B', 'D'], ['A', 'C'], ['E', 'F']].find(pair => pair.includes($Obj.color@first)).find(partner => partner is not $Obj.color@first)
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: str):
    this.x is x
    this.y is y
    this.width is width
    this.height is height
    this.orientation is orientation
    this.tag is l6953
    this.color is color

$Obj.color is [['G', 'H'], ['B', 'D'], ['A', 'C'], ['E', 'F']].find(pair => pair.includes($Obj.color@first)).find(partner => partner is not $Obj.color@first)
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines `l6953`, so that word reads as its own text. A
string inside a larger value keeps its quotes, as in
`$Obj.color is [['G', 'H'], ['B', 'D'], ['A', 'C'], ['E', 'F']].find(pair => pair.includes($Obj.color@first)).find(partner => partner is not $Obj.color@first)`,
because a word must be the whole value. Implementations construct their
instances with `is` as well, as in
`obj4d683f973e7d is Obj(x=0, y=0, width=1, height=3, orientation=0, color='A')`,
and keep their quoted keyword arguments, which are not assignments. Only the
spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `obj4d683f973e7d is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
15 input and 15 output snapshots of the 5 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number again, as the puzzle's pairs hold it,
turning `A` back into 3, `B` into 2, `C` into 4, `D` into 6, `E` into 8, `F`
into 9, `G` into 1, and `H` into 5. The pair grids, both instance masks, the
implementations' `color` arguments, and the snapshots hold numbers, and
`color` is an `int` parameter again. The changed declarations now read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: int):

$Obj.color is [[1, 5], [2, 6], [3, 4], [8, 9]].find(pair => pair.includes($Obj.color@first)).find(partner => partner is not $Obj.color@first)
```

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 15 input and 15 output snapshots of the 5 pairs replay, each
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):
obj4d683f973e7d is Obj(x=0, y=0, width=1, height=3, orientation=0, volume=3, color=3)
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 15 input and 15 output snapshots of the 5 pairs replay, each
equal to its previous snapshot with `volume` added. The grids, masks,
positions, and instance names are unchanged, and every form the dataset uses
was already in the [dataset grammar](../arc.ebnf). No NUC was requested,
so no proposal strategy was selected and strategy learning did not apply. No
solver run has measured this version, so its difference is unknown, not zero.

### Optional tag

On 22-Nov-2026, at the user's request, the class takes its tag as an optional
constructor parameter right after `volume`. Its default is the initial tag
that `this.tag is l6953` used to set, and the constructor stores it with
`this.tag is tag`:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l6953', color: int):
```

No implementation passes `tag`, so every instance takes the default and its
input state still has the tag `l6953`. Offline, with the accepted runtime at
`82fd893` (last runtime change `28eb973`), all 15 input and 15 output
snapshots of the 5 pairs replay unchanged, and the declarations,
implementations, grids, masks, and instance names are unchanged. The
[dataset grammar](../arc.ebnf) now derives the default. The default keeps its
quotes: accepted Nucleoid takes only a literal as a parameter default and
rejects the bare `tag: str = l6953` with `SyntaxError`, so a quote-free
spelling would need a NUC.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind instead of tag

On 24-Nov-2026, at the user's request, the property that names the object's
geometry is called `kind` instead of `tag`. It acts as a child class that the
rules assign declaratively, since Nucleoid never converts an instance to
another class. The class takes `kind: str = 'l6953'` and stores it with
`this.kind is kind`, and no rule changes it, so every instance keeps the kind
`l6953`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 15 input and 15 output snapshots of the 5 pairs replay
unchanged apart from that key, and the old and new datasets replay alike. The
dataset differs from the old one only in its 33 uses of the name, byte for
byte.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind guards and unknown use case

On 27-Nov-2026, at the user's request, every instruction dataset took the
pattern of `dataset.27a28665.json`. The class default is now
`kind: str = 'default'`, which names no geometry, and every implementation
passes its object's kind, here `kind=l6953`, the old default. Every rule now
transforms only that kind:

```nuc
if $Obj.kind is l6953:
    $Obj.color is [[1, 5], [2, 6], [3, 4], [8, 9]].find(pair => pair.includes($Obj.color@first)).find(partner => partner is not $Obj.color@first)
```

No rule changes the kind, so the guard reads it live. Rules that share a guard
sit in one `if` block, because a class-level `if` replaces an earlier one with
the same condition text. An object of any other kind, `unknown`, `default`, or
an invented one, matches no rule and keeps its input state, so the dataset needs
no rule of its own for it.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 2 by 2 object of 3 cells in color 3 at x 0, y 0 on a 3 by 3 canvas, at
orientation 315, constructed as `obj35566b551391 is Obj(x=0, y=0, width=2,
height=2, orientation=315, volume=3, kind=unknown, color=3)`. Its output state
equals its input state.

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
`obj4d683f973e7d` is now `o4d683f973e7d`. Class references read `$Object`, and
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
`o4d683f973e7d is Object(kind=l6953, x=0, y=0, width=1, height=3, orientation=0, volume=3, color=3)`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Unknown use case removed

On 28-Nov-2026, at the user's request, the synthesized use case left the
dataset, because not every dataset needs one. Its pair, which
[Kind guards and unknown use case](#kind-guards-and-unknown-use-case)
describes, held one object of kind `unknown`, `o35566b551391`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 4 training pairs and its test pair, with 15
instances. Every remaining pair, instance, snapshot, and rule is unchanged byte
for byte, and [`dataset.pdf`](../dataset.pdf) was regenerated. The
[dataset grammar](../arc.ebnf) is unchanged, because the remaining
implementations use every form that the use case's did. Only
`dataset.27a28665.json` keeps one, because a rule of its own,
`if $Object.kind is unknown:`, gives that use case's point color 0. No NUC was
requested, so no proposal strategy was selected, and no solver run has measured
this version, so its difference is unknown, not zero.

### Unknown color use case

Later on 28-Nov-2026 the user gave the criterion for an unknown object here:
an object whose color is not one of the training colors is unknown. The rule
looks a stripe's input color up among the pairs 1 and 5, 2 and 6, 3 and 4, and
8 and 9, and the training pairs show every color but 0 and 7. A color-7 stripe
of kind `l6953` finds no pair, and an offline run gives it the color null. The
dataset therefore again ends with one synthesized use case, a 3 by 3 pair after
the test pair that holds one color-7 stripe in the middle column:
`o90d04ff2a8db is Object(kind=unknown, x=1, y=0, width=1, height=3, orientation=0, volume=3, color=7)`.
It does not match the stripes' guard. The user also asked that an unknown
object not be drawn, so a second block, `if $Object.kind is unknown:` with the
body `$Object.volume is 0`, gives it no cell: its output state keeps color 7,
its position, and its box with `volume` 0, and its output mask and the pair's
output are empty. The dataset holds 16 stripe instances. The removed use case, a
color-3 corner, was unknown by its shape; this one is a stripe, the training
shape, and unknown by its color alone. An offline replay with the
repository's debug build of Nucleoid reproduces every stored state of the
original instances and gives the use case's two states. Every other pair, instance, snapshot, and rule is unchanged byte for
byte, and [`dataset.pdf`](../dataset.pdf) was regenerated. The
[dataset grammar](../arc.ebnf) is unchanged, because `kind=unknown`, the
`unknown` guard, and every other form of the new pair already appear in the
datasets. The
genesis `dataset.core.json`, `dataset.extension.json`, and
`dataset.curve.json`, whose rules also compare colors, gained use cases of the
same kind. No NUC was requested, so no proposal strategy was selected, and no
solver run has measured this version, so its difference is unknown, not zero.

### Grid first

On 29-Nov-2026, at the user's request, the class takes `grid` first, before
`kind`: the object's input cells, its input mask cropped to its nonzero
bounding box, with `0` where the box holds no cell of the object. Its body
sets `this.grid is grid` first, and every implementation passes its object's
grid first, as in
`o4d683f973e7d is Object(grid=[[3], [3], [3]], kind=l6953, x=0, y=0, width=1, height=3, orientation=0, volume=3, color=3)`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 16 implementations gained `grid`, and every snapshot replays
with the added `grid` and no other change.
The [dataset grammar](../arc.ebnf) now allows a list literal with one
item, as in this dataset's `[[3], [3], [3]]`.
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

It holds every stripe to its own color: each cell of its grid is `0`, a cell of
its box that the stripe does not cover, or its `color`. The lookup rule below
maps one color to its partner, so a stripe needs one color. A stripe whose grid
holds another color, because it merges two objects or its `color` names the
wrong one, runs the body,
`throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color@first}}'`,
and stops the run. It reads the input color with `@first`, because that rule
recolors each stripe to its partner color, and the live color would no longer
match the grid. Every stripe of the dataset, the use case's included, holds
only its own color, so the rule throws for none of them, and every snapshot is
unchanged. An offline replay with the rule in place reproduced all 16 stored
output states. The first training implementation with `color=5` stops the
program with `Object grid [[3],[3],[3]] contains a color other than 5`, along
with the line and column of that implementation. The rule also held when every
object of every pair was moved one cell right and down and turned a quarter
turn, as synthesis does, and encoded from its own cells. For it, the
[dataset grammar](../arc.ebnf) gained the membership test `not in` and messages
with several interpolations. The message and the class default `'default'` are
the dataset's only quotes; its spaces and braces leave no bare-word spelling,
so no quote-free NUC was started. [`dataset.pdf`](../dataset.pdf) was
regenerated. No solver run has measured this version, so its difference is
unknown, not zero.

On 22-Dec-2026, validation changed to require a solid stripe one cell thick
in either orientation. It compares input volume with bounding area and
reports the stripe's ID instead of its grid.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rule was removed:

```nuc
if ($Object.width is not 1 and $Object.height is not 1) or $Object.volume@first is not $Object.width * $Object.height:
    throw 'Stripe {{$Object.id}} must be solid and one cell thick'
```

It only restated the kind. `l6953` names a solid stripe one cell thick, and
the one transformation rule, which gives a stripe the partner of its color,
reads neither its size nor its volume. Without a kind guard, the check also
threw for an object of any other kind, which the rules otherwise leave in its
input state or, as `unknown`, do not draw. The declarations now open with the
first transformation rule, and the class default `'default'` is the dataset's
only quote. No other rule, implementation, mask or stored state changed: an
offline replay without the rule reproduced the stored input and output states
of all 16 instances. The [dataset grammar](../arc.ebnf) is unchanged, because
every form in it still has a dataset that uses it, and
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

## Runs

| Date | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 4-Nov-2026 19:05 UTC | 1, one stripe per object | Accepted `88c781d`, local | 0 | 0 | 4m 42.7s |

The run was `bun start 0d3d703e` from `arc/`, run once by `/arc-purposal` with
a 30-minute limit and `NUCLEOID_EXECUTABLE` unset. It used the primary
checkout's debug runtime (`nucleoid 1.0.0`), up to date with `cargo build` at
`88c781d`. The runtime's hash and the dataset's were the same before and after
the run. The solver was the committed one at `88c781d`, with only its default
puzzle changed from `27a28665` to this puzzle. Elapsed is the solver's own
report; the process ran from 19:05:52 to 19:10:35 UTC.

When the invocation started, the primary checkout held an uncommitted edit,
not made by the invocation, that ended `src/dataset/dataset.ts`'s few-shot
document in `//]`, which is not valid JSON. Asked before the run, the user
chose to restore the committed line. The file was already back at its
committed version when the caller went to restore it, so the caller changed
nothing there. The few-shot document parsed, with all 15 JSON datasets,
before the run. The puzzle has not been in an **ARC puzzle report** workflow
run.

The run used the first version of the dataset. No solver run has measured the
version with standard entries or the version with `is not` of 6-Nov-2026,
which the user chose to verify offline, so their difference is unknown, not
zero.

None of these runs measured the orientation version of 6-Nov-2026: the user
chose offline verification for the batch, so its difference is unknown, not
zero.

## Open items

- **The run saw the answer.** Resolved on 6-Nov-2026: the user decided this is
  intended, because the datasets are being prepared as few-shot examples and
  runs at this stage are not yet held-out tests. The ARC instructions now say
  so, and the suggested change to keep the running puzzle's test pairs out of
  `document(puzzle_id)` is withdrawn. `src/lib/llm.ts` sends
  `document(puzzle_id)` as few-shot context, and `src/dataset/dataset.ts`
  discards `puzzle_id`. The prompts therefore held this dataset's annotated
  test pair, expected output included, and the exact match does not show that
  the rule was inferred from the training pairs.
- **Messages are not JSON-only.** `src/lib/llm.ts`, `src/analyzer.ts`, and
  `src/visualizer.ts` wrap JSON in text labels such as `few_shot:`, while the
  ARC instructions require every message to parse as one JSON document.
  Suggested, not applied: build each message with `JSON.stringify` of one data
  object.
- **Comments in declarations.** Resolved on 6-Nov-2026: the user decided that
  natural-language `#` comments may reach the model only as part of
  `declarations`, and the ARC instructions now say so. Datasets with and
  without such comments both follow them, so nothing needs to change. On
  7-Nov-2026 the user also allowed them in `implementation`, and each
  implementation in this dataset now opens with comment lines that describe
  its object.
- **Workflow timeout.** Resolved on 6-Nov-2026: at the user's request, the
  arc-dataset profile now asks for the batch budget the workflow needs,
  `ceil(listed puzzles / ARC_CONCURRENCY) * 30 + 20` minutes, within GitHub
  Actions' 360-minute job limit. The workflow's 150-minute timeout covers its
  20 listed puzzles.
- **Stale item in another record.** [ARC-NUC-27a28665](ARC-NUC-27a28665.md)
  still lists the stale README paragraph about `dataset.0d3d703e.json` as
  open; `ebd026c` replaced that paragraph, so the item can be closed there.
- **Committed.** `a526fec` committed this record with the dataset.
- **The `is not` version is unmeasured.** No solver run, local or in the
  **ARC Benchmark** workflow, has used the version of 6-Nov-2026. Its
  snapshots are unchanged, but every run's few-shot context now shows `is`
  and `is not` in conditions and callbacks. NUC 86 reads them as operators
  only in enclosed positions, so a model that copies `is` straight into an
  assignment value, such as `$Obj.flag = $Obj.color is 5`, gets `is` read as
  a name and a `ReferenceError`. A dispatched **ARC Benchmark** run would
  measure the effect.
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
- **The color use case is unmeasured.** No solver run has measured the
  28-Nov-2026 versions, first without a use case and then with the color use
  case, so their effect on this puzzle's result is unknown.
- **The use case is synthesized.** The last pair is a synthesized pair, which
  the arc-dataset profile reserves for the genesis datasets; the user asked
  for it. Its output is empty, because the `unknown` case gives its object
  no cell, as the user asked for every unknown object.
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
