# ARC-NUC-ed36ccf7 -- Pattern Quarter Turn

Progress record for ARC training puzzle `ed36ccf7`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/ed36ccf7.json`](../data/training/ed36ccf7.json) |
| Instruction dataset | [`dataset.ed36ccf7.json`](../dataset/dataset.ed36ccf7.json): the puzzle's 4 original training pairs and its test pair, 5 pattern instances, one per pair; version 2, with the standard entries and plain fixed anchors, replaces version 1 of `f4cf680` and is committed with this record; orientation labelled by shape and the shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `EXACT` |
| Nucleoid enhancements | [NUC 85](../../docs/nuc-0085.md), Fixed Cross-Property Class Anchors: Automatic-Accepted, because it meets every hard criterion while the run was no exact match and the independent evaluation rejected it; proposal strategy `reuse_first`, learning updated |
| Solver changes | None; suggested changes await review, not applied; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 2 local runs on 5-Nov-2026: version 1 exit 1 before any model call (`OPENROUTER_API_KEY is required`); version 2 on the NUC 85 candidate exit 7, difference 7; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a 3 by 3 canvas holding one pattern of a single color
on a background of zero cells: 7 cells of color 9, 5 of color 6, 5 of color 9,
and 5 of color 2. Not every pattern is connected. The second is two bars, the
full top row and the left two cells of the bottom row, and the fourth is a
lone top-left cell beside a hook of four cells along the right column and the
bottom row. The output keeps the canvas and turns the whole grid a quarter
turn counterclockwise, so the cell in row r and column c moves to row 2 - c
and column r: the right column becomes the top row, and every color keeps its
cell count. Of the square's eight turns and mirrors, only this turn maps every
training input to its output. The third pattern, an L symmetric across the
main diagonal, also fits a top-bottom mirror, but each of the other three
pairs fits only the quarter turn. Every training pattern's box spans its
3 by 3 canvas before and after the turn. The output keeps the input's canvas,
so the dataset is `EXACT`; every training output's pattern spans its canvas,
so `FIT` would frame the same training grids.

`/arc-purposal` chose this puzzle by default: among the 382 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset, its largest
training matrix has the fewest cells, 9, with 72 cells in all its training
matrices. `6e02f1e3` and `794b24be` also have a largest matrix of 9 cells, but
90 and 180 cells in all, so no other puzzle tied on both measures. `ed36ccf7`
had tied on both with [`3c9b0459`](ARC-NUC-3c9b0459.md),
[`74dd1130`](ARC-NUC-74dd1130.md), [`9565186b`](ARC-NUC-9565186b.md), and
[`a85d4709`](ARC-NUC-a85d4709.md), which earlier invocations took.

## Gestalt overview

- **Whole grid.** A 3 by 3 background canvas holds one pattern of a single
  color.
- **Figures.** One figure per grid, the whole pattern, whether or not its
  cells touch.
- **Relations.** The pattern relates to the canvas center, which it turns
  about.
- **Change.** The whole grid turns a quarter turn counterclockwise, so the
  right column becomes the top row.
- **World model.** One object per pair, the whole pattern, with the standard
  entries `x`, `y`, `width`, `height`, and `orientation`. The turn adds 270
  to the orientation and moves `x` and `y` about the canvas center, while
  `width` and `height`, the pattern's own size, stay as they are.

## Dataset

Version 2 holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. Each
grid's whole pattern is one instance of the standard
`Obj(x, y, width, height, orientation)`, tagged `l9100`, and every
implementation passes the pattern box's `width` and `height` after `y`, 3 by 3
in every training pair. The class takes no color, parts list, canvas size, or
matrix of cells: the pattern's cells travel unchanged in its masks. Three
unconditional class-level rules turn every pattern about the canvas center,
each reading the input state with a plain fixed `@first` anchor:

```nuc
$Obj.orientation = ($Obj.orientation@first + 270) % 360
$Obj.x = $Obj.y@first
$Obj.y = canvas_width - $Obj.x@first - $Obj.width@first
```

A counterclockwise quarter turn is 270 degrees clockwise, as
`dataset.6150a2bd.json` adds 180 for its half turn. The box's top row becomes
the turned box's left column, and its right column becomes the turned box's
top row, as far below the top edge as the box was left of the right edge. No
rule changes `width` or `height`: the turn is the orientation's job, so each
output state keeps the input's size, the user's standard for every dataset.
The `x` and `y` rules each read the other's fixed anchor, a cycle that the
accepted runtime before [NUC 85](../../docs/nuc-0085.md) rejected; NUC 85 lets
such fixed-only cycles stand, so version 2 needs a runtime that includes it.
The declarations carry no `#` comments, and the rules create no property. The
[README](../README.md#instruction-datasets) describes the dataset in full.

The caller checked the handoff against the declarative, higher-order, and
gestalt requirements: each relation is stated once over every pattern, no
property restates another, and the plain anchors replace version 1's `.value`
snapshots. It replayed the four training pairs on the NUC 85 candidate, and
all 123 checks passed: grids, masks, boxes, implementations with their sizes,
merges, and input and output snapshots with the rules declared before and
after the instance. The accepted runtime at `491512d` rejects the same rules
with `TypeError: Circular Dependency (line 17, column 1)`.

### Version 2 and the hints

On 5-Nov-2026 the user reran `/arc-purposal ed36ccf7` with the question
"isn't width also changed when object rotated?". Version 1 left `width`
unchanged and had no height, which matched the training pairs only because
every training box is 3 by 3. The first rework answered the question by
swapping width and height with the turn, `$Obj.width = $Obj.height@first.value`
and `$Obj.height = $Obj.width@first.value`, read through `.value` as version
1's `x` and `y` were. The user asked whether that was the right strategy. The
caller found the swap right for the box but the `.value` reads only a
workaround: plain fixed anchors of other properties fail with
`TypeError: Circular Dependency`, because NUC 55 exempts only a rule's own
anchor, and `.value` drops the read's tracking. The user chose to request the
enhancement, so the worker withdrew that draft, restored version 1, and
returned the request.

While the enhancement was prepared, the user set a standard with a second
hint: "Add widht and heigth as a standard entry like class Obj(x: int, y: int,
width: int, height: int, orientation: int ...) and do not change alone with
orientation changes unless object shape changed as well. If object is getting
larger or change always refer to @first like $Obj.width = $Obj.widht@first +
1". Version 2 follows it: the size is a standard entry, the turn leaves it
unchanged, and every rule that computes a changed value reads `@first`. The
training pairs confirm the hint and contradict nothing. The worker fixed the
rules from the training pairs and the hints before it read the test pair, and
the same rules reproduce the test pair. That pair had been visible in version
1's file and README paragraph, which this rework replaced; the change from
version 1 comes from the hints and NUC 85, not from the test pair.

The same day the user asked to apply the standard to every dataset. The other
22 datasets moved to the standard entries in this invocation, as the
"Standard entries" sections of their records describe, and the arc-dataset
profile now states the standard.

### Versions

| Version | Source | Class | Rules |
| --- | --- | --- | --- |
| 1 | `/arc-purposal` default pick, committed in `f4cf680` | `Obj(x, y, orientation, width)` | the turn, with `x` and `y` reading each other's `@first` anchor through `.value` |
| 2 | `/arc-purposal ed36ccf7` with the two hints, on NUC 85 | `Obj(x, y, width, height, orientation)` | the same turn with plain `@first` anchors and no size rule |

Version 1's rules read both anchors with `.value`, because the accepted
runtime rejected the plain anchors as a cycle:

```nuc
$Obj.orientation = ($Obj.orientation@first + 270) % 360
$Obj.x = $Obj.y@first.value
$Obj.y = canvas_width - $Obj.x@first.value - $Obj.width
```

Both versions start from the big picture, each grid's whole pattern as one
object whether or not its cells touch, and never go down to pieces or single
cells. One choice the training pairs cannot settle remains: every training
box spans its canvas, so turning the pattern in place, with `orientation`
alone, as `dataset.3c9b0459.json` states its half turn, also reproduces every
training output. Both versions turn it about the canvas center instead, as
`dataset.6150a2bd.json` does, because these patterns lie on a background of
zero cells, so their boxes need not span the canvas, and a turn of the whole
grid moves a box that does not. Version 1's worker fixed that choice from the
training pairs before it read the test pair. Each training grid holds one
pattern and relates it to nothing else, so the rules need no population
operation such as `filter` or `some`.

The worker rewrote the dataset and its README paragraph. The puzzle's entry in
the **ARC puzzle report** workflow's list, its 19th of 20 puzzles, was already
there. The solver's default puzzle in `src/app.ts` already named `ed36ccf7`,
set by `dd0cd5d`, so this invocation left it unchanged. After the run,
`521aa3c` set the default to the genesis puzzle `3aa6fb7a`, a later change
this record keeps.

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

One of the five patterns changed: the third training pattern is a corner whose
full bottom row and right column meet at the bottom-right vertex of its box,
135 in its input, and the quarter-turn rule, which adds 270, makes it 45 in
its output, where the vertex lies at the top right. The other patterns have no
direction and stay 0 in their inputs and 270 in their outputs. No rule
changed, and the gestalt overview now says that the turn adds 270 to the
orientation.

The grids, masks, positions, instance names, tags, and every other property
are as before; only the orientation values changed, so the world model keeps
its level.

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
colors as letters ranked by count: 9 as `A`, 6 as `B`, 2 as `C`, and 5 as `D`.
Mapping the letters back reproduces the puzzle's pairs cell for cell.

The class and rules hold no color, so only the pair grids and both instance
masks changed; the declarations and implementations are unchanged.

Every snapshot was regenerated with the accepted runtime at `adc282a` and
equals its earlier snapshot byte for byte, so the rules behave as before;
instance names, positions, sizes, orientations, and tags are unchanged. `Matrix.silhouette` now also takes letters, so the
orientation call's few-shot crops read exactly as before. No solver run has
measured this version, so its difference is unknown, not zero.

## Decision: fixed cross-property anchors (NUC 85)

- **Gap.** A quarter turn needs `x` to take the input `y` and `y` to take a
  value computed from the input `x`, so each rule reads the other's fixed
  `@first` anchor. The accepted runtime treated a rule's read of another
  property's anchor as a dependency on that property, so the two rules form a
  class cycle: `$Obj.x = $Obj.y@first` with
  `$Obj.y = canvas_width - $Obj.x@first - $Obj.width@first` raised
  `TypeError: Circular Dependency (line 17, column 1)`. NUC 55 exempts only a
  rule's own fixed anchor, and `.value` breaks the cycle by freezing the read.
- **Evidence.** The worker reduced the gap to general programs on the accepted
  runtime: a two-property `Box` swap, a `Point` coordinate swap, a rectangle's
  quarter turn in a square, and a three-property rotation mixing `@0` and
  `@first` each raised `TypeError: Circular Dependency`, at lines 5, 5, 8 and
  7. Their `.value` spellings gave the needed values, and a tracked reader
  beside a `.value` reader showed that the snapshot stays stale after the read
  slot is recreated. Cycles with a live or moving read had to keep their error.
- **What NUC 85 adds.** A class cycle made only of fixed history reads of the
  same instance's properties, `@first`, `@0`, or a literal `@n`, is no longer a
  circular dependency, and those reads stay tracked. A cycle with a live,
  moving or other edge still raises the error.
- **Numbering.** The proposal was drafted as NUC 83. Before its handoff,
  another session recorded NUC 83 and NUC 84, so the caller renumbered it to 85
  and re-pinned it to the accepted revision `491512d`, with a fresh baseline,
  rubric and strategy selection. The superseded trial was never evaluated.
- **Preparation.** The Rust improvement pass found that an early prototype's
  queue let a rule skip any path back to itself, so a reasoning-selection
  cycle stopped erroring and another grew memory without bound. The proposer
  fixed it before the frozen handoff and pinned both programs in regression
  tests.
- **Strategy and learning.** A user-authorized empty-history genesis policy
  selected `reuse_first`, the cold-start first arm, and the proposer
  generalized NUC 55's exemption, tracking frame and graph-node storage instead
  of adding a mechanism. Learning updated: the independent evaluator's
  advisory reward was -1, because one of its behavior checks failed although
  usefulness was demonstrated, and the learner wrote one checkpoint from it.
  Nothing from this puzzle's run fed the reward.
- **Outcome.** The independent evaluator found every hard criterion passed:
  the build, warning-denied Clippy and formatting; the full `cargo test`, with
  2,574 tests passed and every accepted test present; and backward
  compatibility, with 9,254 accepted programs unchanged apart from a
  `Date.now()` case and every changed result a former `Circular Dependency`.
  Its policy decision was Rejected: fixed-only cycles whose rules build fresh
  objects never settle, although NUC 85 says such cycles settle, and cascades
  across thousands of instances slow down sharply. The run below was no exact
  match, so NUC 85 is Automatic-Accepted, integrated unchanged by `3592d4b`;
  its Evaluation section records the findings.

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
    this.tag is l9100

$Obj.orientation is ($Obj.orientation@first + 270) % 360

$Obj.x is $Obj.y@first

$Obj.y is canvas_width - $Obj.x@first - $Obj.width@first
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines `l9100`, so that word reads as its own text.
Implementations construct their instances with `is` as well, as in
`obje9d9d1e44f0a is Obj(x=0, y=0, width=3, height=3, orientation=0)`. Only the
spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `obje9d9d1e44f0a is Obj(...)` reads as three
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
turning `A` back into 9, `B` into 6, `C` into 2, and `D` into 5. The pair
grids and both instance masks hold numbers. The declarations and
implementations name no color, so they and the snapshots are unchanged.

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 5 input and 5 output snapshots of the 5 pairs replay
unchanged. The pair grids equal the puzzle's pairs cell for cell, and the
grids, masks, and snapshots are again those of the version before the letters.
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
obje9d9d1e44f0a is Obj(x=0, y=0, width=3, height=3, orientation=0, volume=7)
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
that `this.tag is l9100` used to set, and the constructor stores it with
`this.tag is tag`:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l9100'):
```

No implementation passes `tag`, so every instance takes the default and its
input state still has the tag `l9100`. Offline, with the accepted runtime at
`82fd893` (last runtime change `28eb973`), all 5 input and 5 output snapshots
of the 5 pairs replay unchanged, and the declarations, implementations, grids,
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
`this.kind is kind`, and no rule changes it, so every instance keeps the kind
`l9100`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 5 input and 5 output snapshots of the 5 pairs replay unchanged
apart from that key, and the old and new datasets replay alike. The dataset
differs from the old one only in its 13 uses of the name, byte for byte.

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
    $Obj.orientation is ($Obj.orientation@first + 270) % 360
    $Obj.x is $Obj.y@first
    $Obj.y is canvas_width - $Obj.x@first - $Obj.width@first
```

No rule changes the kind, so the guard reads it live. Rules that share a guard
sit in one `if` block, because a class-level `if` replaces an earlier one with
the same condition text. An object of any other kind, `unknown`, `default`, or
an invented one, matches no rule and keeps its input state, so the dataset needs
no rule of its own for it.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 3 by 3 object of 5 cells in color 9 at x 0, y 0 on a 3 by 3 canvas, at
orientation 0, constructed as `obj000d5e66bfbf is Obj(x=0, y=0, width=3,
height=3, orientation=0, volume=5, kind=unknown)`. Its output state equals its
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
`obje9d9d1e44f0a` is now `oe9d9d1e44f0a`. Class references read `$Object`, and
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
`oe9d9d1e44f0a is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=7)`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Unknown use case removed

On 28-Nov-2026, at the user's request, the synthesized use case left the
dataset, because not every dataset needs one. Its pair, which
[Kind guards and unknown use case](#kind-guards-and-unknown-use-case)
describes, held one object of kind `unknown`, `o000d5e66bfbf`; no rule names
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
`oe9d9d1e44f0a is Object(grid=[[9, 0, 0], [9, 9, 9], [9, 9, 9]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=7)`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 5 implementations gained `grid`, and every snapshot replays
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
if $Object.grid.length is not $Object.height or any row in $Object.grid: row.length is not $Object.width:
    throw 'Object grid {{$Object.grid}} does not have {{$Object.height}} rows of {{$Object.width}} cells'
```

It holds every pattern's grid to its box: `height` rows of `width` cells each.
The rules below turn the pattern a quarter turn and move its box across the
canvas. A grid of another size, cropped wrongly or from another object, runs
the body,
`throw 'Object grid {{$Object.grid}} does not have {{$Object.height}} rows of {{$Object.width}} cells'`,
and stops the run. No rule changes `width` or `height`, so the condition reads
them live. Every pattern of the dataset fills its box, so the rule throws for
none of them, and every snapshot is unchanged. An offline replay with the rule
in place reproduced all 5 stored output states. The first training
implementation with `width=4` stops the program with
`Object grid [[9,0,0],[9,9,9],[9,9,9]] does not have 3 rows of 4 cells`, along
with the line and column of that implementation. The rule also held when every
object of every pair was moved one cell right and down and turned a quarter
turn, as synthesis does, and encoded from its own cells. For it, the
[dataset grammar](../arc.ebnf) gained messages with several interpolations. The
message and the class default `'default'` are the dataset's only quotes; its
spaces and braces leave no bare-word spelling, so no quote-free NUC was
started. [`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has
measured this version, so its difference is unknown, not zero.

On 22-Dec-2026, validation changed to require the pattern's original box
to fit on the input canvas before the quarter turn. The exception names
the pattern by ID without reading its grid.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rule was removed:

```nuc
if ($Object.x@first < 0 or $Object.x@first + $Object.width > canvas_width) or ($Object.y@first < 0 or $Object.y@first + $Object.height > canvas_height):
    throw 'Pattern {{$Object.id}} must fit on the input canvas'
```

It could never fail. The solver measures a pattern's position and size from
its cells on the input canvas, so a measured pattern always fits there. The
declarations now open with the first transformation rule, and the class
default `'default'` is the dataset's only quote. No other rule,
implementation, mask or stored state changed: an offline replay without the
rule reproduced the stored input and output states of all 5 instances. The
[dataset grammar](../arc.ebnf) is unchanged, because every form in it still
has a dataset that uses it, and [`dataset.pdf`](../dataset.pdf) was
regenerated. No solver run has measured this version, so its difference is
unknown, not zero.

## Runs

| Date | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 5-Nov-2026 07:50 UTC | 1, one pattern per object | Accepted `161e65d`, local | 1 | Unknown: `Error: OPENROUTER_API_KEY is required` | 0.7s |
| 5-Nov-2026 23:11 UTC | 2, standard entries | NUC 85 candidate on `491512d`, local | 7 | 7 | 2m 29.4s |

The first run was `bun start ed36ccf7` from `arc/`, run once by
`/arc-purposal` with a 30-minute limit and `NUCLEOID_EXECUTABLE` unset, after
`bun install --frozen-lockfile` reported no changes. It used the primary
checkout's debug runtime (`nucleoid 1.0.0`), built with `cargo build` at
`161e65d`, and the committed solver at `161e65d` with only its default puzzle
changed. It stopped in the analyzer's first model call,
`analyzer.declarations`, where `src/lib/openrouter.ts` raised
`OPENROUTER_API_KEY is required`, before any model request, prediction, or
score. Its difference is therefore unknown, not zero, and the solver wrote no
`logs/ed36ccf7.log.json`. The solver reported no elapsed time, so elapsed is
the process's run from 07:50:24.3 to 07:50:25.0 UTC. The hashes of the
runtime, the dataset, and `src/app.ts` were the same before and after the run.
The invocation authorizes one run, so none was repeated.

The second run was `bun start ed36ccf7` from `arc/`, run once by
`/arc-purposal` with a 30-minute limit and `NUCLEOID_EXECUTABLE` set to a copy
of the frozen NUC 85 candidate's debug build (`nucleoid 1.0.0`), after
`bun install --frozen-lockfile` reported no changes. The solver was the
committed `491512d`, its default puzzle already `ed36ccf7`, and its few-shot
context held every instruction dataset in the working tree: version 2 of this
dataset and the 22 others moved to the standard entries, all uncommitted at
the time. The run ended in a mismatch with exit status 7 and a difference of
7, in 2m 29.4s by the solver's own report; the process ran from 23:11:32.8 to
23:14:02.8 UTC. Its log records no error. The hashes of the candidate runtime,
the dataset, and `src/app.ts` were the same before and after the run, and no
commit landed during it. The invocation authorizes one run, so none was
repeated.

None of these runs measured the orientation version of 6-Nov-2026: the user
chose offline verification for the batch, so its difference is unknown, not
zero.

## Open items

- **A run sees the answer.** Resolved on 6-Nov-2026: the user decided this is
  intended, because the datasets are being prepared as few-shot examples and
  runs at this stage are not yet held-out tests. The ARC instructions now say
  so, and the suggested change to keep the running puzzle's test pairs out of
  `document(puzzle_id)` is withdrawn. `src/lib/llm.ts` sends
  `dataset.document(puzzle_id)` as few-shot context, and
  `src/dataset/dataset.ts` discards `puzzle_id`. The second run's prompts
  therefore held version 2's annotated test pair, expected output included,
  and an exact match would not have shown that the turn was inferred from the
  training pairs. Its mismatch is not explained here, because the run's log
  shows the expected grid and this record does not read it;
  `/arc-debug ed36ccf7` can investigate the log separately.
- **Messages are not JSON-only.** `src/lib/llm.ts`, `src/analyzer.ts`, and
  `src/visualizer.ts` still wrap JSON in text labels such as `few_shot:`,
  `control_id:`, `train_dataset:`, and `json_format:`, while the ARC
  instructions require every message to parse as one JSON document.
  Suggested, not applied: build each message with `JSON.stringify` of one
  data object.
- **NUC 85's settlement claim.** NUC 85 is accepted with a claim its
  evaluation disproved: a fixed-only cycle whose rules build fresh objects,
  such as `$Pair.a = {v: $Pair.b@first}` with `$Pair.b = {v: $Pair.a@first}`,
  reaches the 100,000-step limit and raises
  `TypeError("Propagation did not settle")` instead of settling, and one input
  that wakes the cycles of thousands of instances runs far slower than the
  accepted equivalent. A follow-up proposal should make such cycles settle or
  document the limit, and bound the cascade cost. This dataset's rules read
  numbers, so they settle.
- **The standard-entries migration.** At the user's request, the other 22
  datasets, their README paragraphs, the README's Analysis examples, 18
  progress records and the arc-dataset profile moved to the standard entries
  in this invocation, and `521aa3c` committed them with this dataset. Every
  migrated snapshot replays offline on the accepted runtime and on NUC 85, but
  no solver run has measured the migrated datasets yet. The genesis
  dataset `dataset.core.json` also moves its grown corners' origins, so its
  output states now place each 3 by 3 box where its output mask starts.
- **Comments in declarations.** Resolved on 6-Nov-2026: the user decided that
  natural-language `#` comments may reach the model only as part of
  `declarations`, and the ARC instructions now say so. Datasets with and
  without such comments both follow them, so nothing needs to change. On
  7-Nov-2026 the user also allowed them in `implementation`, and each
  implementation in this dataset now opens with comment lines that describe
  its object.
- **Workflow timeout wording.** Resolved on 6-Nov-2026: at the user's request,
  the arc-dataset profile now asks for the batch budget the workflow needs,
  `ceil(listed puzzles / ARC_CONCURRENCY) * 30 + 20` minutes, within GitHub
  Actions' 360-minute job limit. The workflow's 150-minute timeout covers its
  20 listed puzzles.
- **Resolved.** At `491512d` `bun run typecheck` and `bun run lint` pass, so
  the lint failures of `161e65d` are gone. NUC 85 answers the earlier question
  whether the fixed anchors of other properties should stop counting as
  dependencies.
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
