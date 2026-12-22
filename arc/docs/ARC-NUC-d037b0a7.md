# ARC-NUC-d037b0a7 -- Downward Bars

Progress record for ARC training puzzle `d037b0a7`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/d037b0a7.json`](../data/training/d037b0a7.json) |
| Instruction dataset | [`dataset.d037b0a7.json`](../dataset/dataset.d037b0a7.json): the puzzle's 3 original training pairs and its test pair, 11 point instances (3, 3, 2, and 3 per pair); version 2, which reads the canvas height from the solver's `canvas_height`, committed in `f771c15` and moved to the standard entries in `521aa3c`, replacing version 1, which `81c0208` committed; shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; since 27-Nov-2026 no rule changes `kind`, so every output keeps its input kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested |
| Solver changes | On 4-Nov-2026, at the user's request, every `nucleoid.run` call in `src/analyzer.ts` and `src/visualizer.ts` declares `canvas_width` and `canvas_height` at the start of its program; one suggested change awaits review, not applied; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 1 local run on 3-Nov-2026 for version 1, exit 0; version 2 not run; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a 3 by 3 canvas with two or three single-cell points
of different colors, no two in the same column. The output keeps the canvas
and extends every point straight down, in its own color, to the bottom row. A
point on the top row becomes a three-cell bar, a point on the middle row a
two-cell bar, and a point on the bottom row stays a single cell. The bottom
comes from the canvas, not from the other points: in the second and third
training pairs the lowest point is on the middle row, yet the bars reach the
bottom row. The third training output keeps an empty right column, which
`FIT` would crop, so the dataset is `EXACT`.

## Gestalt overview

- **Whole grid.** A 3 by 3 background canvas with two or three single-cell
  points, each of its own color and no two in the same column.
- **Figures.** Each point is a whole figure: its own color sets it apart, and
  it touches no other point through an edge.
- **Relations.** None between points. Each relates only to the canvas's
  bottom edge, which every bar reaches even where no point is on the bottom
  row.
- **Change.** Every point extends straight down in its own color to the
  bottom row, becoming a vertical bar.
- **World model.** One object per point, the figure seen first, whose bar
  takes its height from the canvas.

## Dataset

The dataset holds the three original training pairs in source order, followed
by the original test pair at the same level. Every nonzero input cell is one
instance of `Obj(x, y, orientation, color)`, tagged `l7544`, a single point,
as in `dataset.0ca9ddb6.json`; no object carries the canvas size or a cell
matrix. The rules read the canvas's height from `canvas_height`, which the
solver declares at the start of every program. Two unconditional class-level
rules turn every point into a bar:

```nuc
$Obj.tag = 'l6953'
$Obj.bar_height = canvas_height - $Obj.y
```

`l6953` is a vertical bar, as in `dataset.9af7a82c.json`. `bar_height` is
absent from the input states. `x` and `y` keep the point's position, which is
the bar's top cell, and orientation is 0 in both states. Each bar depends only
on its own point and the canvas, so no rule relates objects to each other.
Like the other ten datasets since `e1bdb5a`, the declarations carry `#`
comments; the native snapshots are the same without them. The
[README](../README.md#instruction-datasets) describes the dataset in full.

The arc-dataset worker fixed the rules from the training pairs before reading
the test pair, and the three training outputs already matched by then. The
same rules reproduce the test pair. `arc/README.md` already held a paragraph
for this dataset from `feef5f8`, although no dataset file was ever committed.
That paragraph already described this model, so the worker kept it and added
only that the rules also set the output tag. It also added `d037b0a7` to the
**ARC puzzle report** workflow's `ARC_PUZZLES` list.

### Versions

| Version | Source | Instances | Rules |
| --- | --- | --- | --- |
| 1 | `/arc-purposal d037b0a7`, committed in `81c0208` | One per nonzero input cell, a point tagged `l7544` with `color` and `canvas_height`: 11 | The output tag and `$Obj.bar_height = $Obj.canvas_height - $Obj.y` |
| 2 | The user's request on 4-Nov-2026 that every `nucleoid.run` call declare `canvas_width` and `canvas_height`, so that datasets need not carry them | The same points, without `canvas_height`: 11 | The two rules above |

Version 2 removes `canvas_height` from the class, the 11 implementations, and
their snapshots, and its rule reads the solver's variable instead of the
property. Regenerated with the accepted runtime, built at `6d3acec`, from
programs that start with the same canvas declarations as the solver's
`nucleoid.run` calls, every input and output state equals version 1's
without `canvas_height`, including each `bar_height`, so the rules still
reproduce every pair. Instance names, masks, pair grids, and the output canvas
are unchanged.

### Gestalt review

On 5-Nov-2026 the dataset was checked against the gestalt requirement, which
`/arc-purposal` and the arc-dataset profile added on 4-Nov-2026, after this
dataset was written: start from the big picture, the figures each grid shows,
and go down to single cells only when that cannot express what the training
pairs show. Version 2 meets it. Each nonzero cell of a training input has a
color of its own and touches no other through an edge, so each point is a
whole figure, not a piece of a larger shape, and each grows into its own bar.
Nothing needs to change.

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
$Obj.tag = 'l6953'
$Obj.height = canvas_height - $Obj.y@first
```

`bar_height` became the standard `height`: `$Obj.height = canvas_height -
$Obj.y@first`, which reads the point's input row. The migration worker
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
confirmed: each point is 0, and so is its output, a vertical bar along its
axis or the point itself. Only the comment line changed, so the class, the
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
colors as letters ranked by count: 4 as `A`, 2 as `B`, 8 as `C`, 7 as `D`, 6
as `E`, and 3 as `F`. Mapping the letters back reproduces the puzzle's pairs
cell for cell.

The pair grids, both instance masks, the implementations' `color` arguments,
and the snapshots use those letters, and `color` is now a `str` parameter. The
rules name no color, so they are unchanged.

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
    this.tag is l7544
    this.color is color

$Obj.tag is l6953

$Obj.height is canvas_height - $Obj.y@first
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines any of `l7544` and `l6953`, so those words
read as their own text. Implementations construct their instances with `is` as
well, as in
`obj7ed0b8b9b5eb is Obj(x=2, y=0, width=1, height=1, orientation=0, color='E')`,
and keep their quoted keyword arguments, which are not assignments. Only the
spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `obj7ed0b8b9b5eb is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
11 input and 11 output snapshots of the 4 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number again, as the puzzle's pairs hold it,
turning `A` back into 4, `B` into 2, `C` into 8, `D` into 7, `E` into 6, and
`F` into 3. The pair grids, both instance masks, the implementations' `color`
arguments, and the snapshots hold numbers, and `color` is an `int` parameter
again. The changed declarations now read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: int):
```

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 11 input and 11 output snapshots of the 4 pairs replay, each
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
obj7ed0b8b9b5eb is Obj(x=2, y=0, width=1, height=1, orientation=0, volume=1, color=6)
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 11 input and 11 output snapshots of the 4 pairs replay, each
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l7544', color: int):
```

No implementation passes `tag`, so every instance takes the default and its
input state still has the tag `l7544`. Offline, with the accepted runtime at
`82fd893` (last runtime change `28eb973`), all 11 input and 11 output
snapshots of the 4 pairs replay unchanged, and the declarations,
implementations, grids, masks, and instance names are unchanged. The
[dataset grammar](../arc.ebnf) now derives the default. The default keeps its
quotes: accepted Nucleoid takes only a literal as a parameter default and
rejects the bare `tag: str = l7544` with `SyntaxError`, so a quote-free
spelling would need a NUC.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind instead of tag

On 24-Nov-2026, at the user's request, the property that names the object's
geometry is called `kind` instead of `tag`. It acts as a child class that the
rules assign declaratively, since Nucleoid never converts an instance to
another class. The class takes `kind: str = 'l7544'` and stores it with
`this.kind is kind`, and its rules move instances to the kind `l6953` with
`$Obj.kind is`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 11 input and 11 output snapshots of the 4 pairs replay
unchanged apart from that key, and the old and new datasets replay alike. The
dataset differs from the old one only in its 26 uses of the name, byte for
byte.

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
    $Obj.kind is l6953
    $Obj.height is canvas_height - $Obj.y@first
    $Obj.volume is $Obj.width * $Obj.height
```

At the user's request the guard reads the live kind, which gives the same states
although the rules change the kind. Rules that share a guard sit in one
`if` block, because a class-level `if` replaces an earlier one with the same
condition text. An object of any other kind, `unknown`, `default`, or an
invented one, matches no rule and keeps its input state, so the dataset needs no
rule of its own for it.

The statements of its block run in order, so the volume rule follows the height
rule that it reads.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 3 by 3 object of 7 cells in color 4 at x 0, y 0 on a 3 by 3 canvas, at
orientation 0, constructed as `objd85b9ccde050 is Obj(x=0, y=0, width=3,
height=3, orientation=0, volume=7, kind=unknown, color=4)`. Its output state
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
`obj7ed0b8b9b5eb` is now `o7ed0b8b9b5eb`. Class references read `$Object`, and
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
`o7ed0b8b9b5eb is Object(kind=l7544, x=2, y=0, width=1, height=1, orientation=0, volume=1, color=6)`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Kinds never change

On 27-Nov-2026, at the user's request, no rule changes `kind` any more. The
statement `$Object.kind is l6953` left the `if $Object.kind is l7544:` block, so
each point keeps its input kind, `l7544`, in its output state, and the guard
reads the live kind, which never changes. The rules now read:

```nuc
if $Object.kind is l7544:
    $Object.height is canvas_height - $Object.y@first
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
describes, held one object of kind `unknown`, `od85b9ccde050`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 3 training pairs and its test pair, with 11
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
`o7ed0b8b9b5eb is Object(grid=[[6]], kind=l7544, x=2, y=0, width=1, height=1, orientation=0, volume=1, color=6)`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 11 implementations gained `grid`, and every snapshot replays
with the added `grid` and no other change.
The [dataset grammar](../arc.ebnf) now allows a list literal with one
item, as in this dataset's `[[6]]`.
No solver run has measured the change, so its difference is unknown, not
zero.

### Validation rule

On 2-Dec-2026, at the user's request ("Add validation rule and if fails throw
error in each dataset, but try to make it more declarative"), the declarations
open with a validation rule, which throws when an object, whatever its kind,
breaks the assumption that the rules make:

```nuc
if $Object.grid is not [[$Object.color]]:
    throw 'Object grid {{$Object.grid}} is not one cell of color {{$Object.color}}'
```

It holds every point to a single cell of its color: its grid must be the
one-row, one-column list `[[color]]`, and `is not` compares the two lists by
their contents. The rule below extends a 1 by 1 point down to the bottom row as
a column one cell wide. A larger object, or a point whose `color` names another
color, runs the body,
`throw 'Object grid {{$Object.grid}} is not one cell of color {{$Object.color}}'`,
and stops the run. No rule changes `color`, so the condition reads it live.
Every point of the dataset is one cell of its color, so the rule throws for
none of them, and every snapshot is unchanged. An offline replay with the rule
in place reproduced all 11 stored output states. The first training
implementation with `grid=[[6, 6]]` stops the program with
`Object grid [[6,6]] is not one cell of color 6`, along with the line and
column of that implementation. The rule also held when every object of every
pair was moved one cell right and down and turned a quarter turn, as synthesis
does, and encoded from its own cells. For it, the
[dataset grammar](../arc.ebnf) gained a one-item list inside an expression and
messages with several interpolations. The message and the class default
`'default'` are the dataset's only quotes; its spaces and braces leave no
bare-word spelling, so no quote-free NUC was started.
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

On 22-Dec-2026, validation changed to require input width, height and volume
of one before extending a point into a column. It reports the point's ID
instead of inspecting its pixels.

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
output states of all 11 instances. The [dataset grammar](../arc.ebnf) is
unchanged, because every form in it still has a dataset that uses it, and
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

## Runs

| Date | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 3-Nov-2026 06:15 UTC | 1, one point per nonzero cell | Accepted `e1bdb5a` | 0 | 0 | 3m 3.8s |

The run was `bun start d037b0a7` from `arc/`, run once by `/arc-purposal` with
a 30-minute limit. It used the primary checkout's debug runtime
(`nucleoid 1.0.0`), the same binary that produced the dataset's snapshots.
`cargo build` could not replace that binary, because an open `nucleoid.exe`
REPL locked it. It had been built after the last runtime commit, `4c57af8`
(NUC 75), and since that build only uncommitted REPL edits in `src/terminal/`
and an uncommitted `rand` dependency had changed, so it ran the accepted
runtime. Its hash was the same before and after the run. Elapsed is the
solver's own report. The puzzle has not been in an **ARC puzzle report**
workflow run. Version 2 has not been run; measuring it takes a new
`/arc-purposal d037b0a7` invocation, which authorizes its one run.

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
  discards `puzzle_id`. The prompt therefore held this puzzle's annotated test
  pair, expected output included, and the exact match does not show that the
  rule was inferred from the training pairs.
- **Canvas height, resolved by version 2.** In version 1 the model had to
  fill in `canvas_height` for the test instance, although `value()` in
  `src/visualizer.ts` sends only the cropped mask with `input_x` and
  `input_y`, not the test canvas's size. Since 4-Nov-2026 every `nucleoid.run`
  call declares `canvas_width` and `canvas_height` at the start of its
  program, from the test input in the visualizer, and version 2 reads
  `canvas_height` from there, so the model no longer supplies it. This
  replaces the earlier suggestion to pass the test input's row and column
  counts to `visualizer.value`. `dataset.6150a2bd.json` and
  `dataset.44f52bb0.json` read the variables the same way.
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
- **Stale README text.** `arc/README.md` still describes
  `dataset.0d3d703e.json`, `dataset.27a28665.json`, and
  `dataset.44f52bb0.json`, which do not exist. Its GitHub Actions paragraph
  names four puzzles, while the workflow now lists eight.
- **Committed.** `f771c15` committed version 2, its README paragraph, the
  solver change in `src/analyzer.ts`, `src/visualizer.ts`, and `src/app.ts`,
  and this record's update. Version 1,
  its README paragraph, the workflow entry, and this record's first version
  were committed in `81c0208`.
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
