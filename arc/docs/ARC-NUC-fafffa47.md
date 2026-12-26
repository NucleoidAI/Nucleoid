# ARC-NUC-fafffa47 -- Shared Panel Holes

Progress record for ARC training puzzle `fafffa47`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/fafffa47.json`](../data/training/fafffa47.json) |
| Instruction dataset | [`dataset.fafffa47.json`](../dataset/dataset.fafffa47.json): 5 original training pairs followed by 1 test pair, 12 whole panel-figure instances, written on 9-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; since 27-Nov-2026 no rule changes `kind`, so every output keeps its input kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested; accepted Nucleoid expresses the model. A quote-free NUC for other datasets' quotes was drafted and then withdrawn before evaluation, once the accepted [NUC 95](../../docs/nuc-0095.md) made those quotes expressible |
| Solver changes | Suggested, not applied: an output canvas mode that frames one panel, and class declarations that stay in `declarations[0]`; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 1 local run on 9-Nov-2026: exit 1, a failed run, `ReferenceError: Obj is not defined` in the analysis stage; difference unknown |
| Updated | 25-Dec-2026 |

## Puzzle

Every training input is a 6 by 3 canvas, 6 rows of 3 columns, holding two
3 by 3 panels stacked vertically: a color-9 figure in the top panel and a
color-1 figure in the bottom panel. Each output is one 3 by 3 panel that lays
the two panels over each other at matching panel coordinates. A position
takes color 2 when both panels leave it empty, and background otherwise. The
panels' colors do not matter, only which positions each figure covers.

This puzzle was selected without an explicit ID. Among the 371 non-genesis
training puzzles without a canonical dataset, its largest training input or
output has 18 cells, the fewest, and its training matrices total 135 cells.
Selection used the training pairs alone.

## Gestalt overview

- **Whole grid.** Each input is two stacked silhouette panels, and each
  output is a single panel the size of one of them: the two become one
  registered overlay.
- **Figures.** The whole figure of each panel is an object, including any
  disconnected pieces. The cells it leaves open in its panel are its holes.
- **Relations.** The panels share one coordinate frame, each read from its
  own top-left corner. Only the positions each figure leaves open relate the
  two; colors and the figures' own boxes play no part.
- **Change.** The panels are laid over each other and only the positions
  that both leave open are painted color 2; everything a figure covers
  becomes background. It is the complement of the union that
  [ARC-NUC-dae9d2b5](ARC-NUC-dae9d2b5.md) composes.
- **World model.** Two whole panel figures per pair, each carrying its
  panel's open cells as `holes`, so the objects are the figures seen first.
  The overlay of `dae9d2b5`, which composes the figures' own masks, falls
  short: merging masks only adds nonzero cells, so no composition of the
  figures' masks gives the cells neither covers. Listing those cells from
  the figures alone would need a rule to enumerate a panel's cells, and
  accepted Nucleoid has no integer range for it. The holes, the figure read
  as a stencil, keep the model at the figure level.

## Dataset

The canonical dataset contains the five original training pairs in source
order followed by the original test pair at the same level. Every pair
retains its original patterns, positions, dimensions, and zero cells, and
both instance masks keep their complete canvases. Colors stay numbers, as the
puzzle holds them.

Each `Obj` takes the standard entries and `holes`, the `[column, row]` cells
of its panel that the figure leaves empty, counted from the panel's top-left
corner. One rule keeps the holes that every panel shares, with the
quantifier `all` of [NUC 62](../../docs/nuc-0062.md) over the class
population and the deep-equality `includes` of
[NUC 61](../../docs/nuc-0061.md); the others paint them color 2 and move
the box to their bounding box with the list extremes of
[NUC 69](../../docs/nuc-0069.md):

```nuc
# Orientation is the direction an object points, in degrees clockwise from north (0 up, 90 right, 180 down, 270 left)
# Each object is the whole figure of one panel, the top or bottom half of the canvas, including any disconnected pieces.
# holes are the [column, row] cells of its panel that the figure leaves empty, counted from the top-left corner of the panel.
class Obj(x: int, y: int, width: int, height: int, orientation: int, holes: list):
    this.x is x
    this.y is y
    this.width is width
    this.height is height
    this.orientation is orientation
    this.tag is l9100
    this.holes is holes

$Obj.tag is l8372

# Overlay the panels and keep the holes that every panel shares.
$Obj.points is $Obj.holes.filter(hole => all figure in Obj: figure.holes.includes(hole))

$Obj.fill_color is 2

$Obj.x is $Obj.points.min(point => point[0])

$Obj.y is $Obj.points.min(point => point[1])

$Obj.width is $Obj.points.max(point => point[0]) - $Obj.x + 1

$Obj.height is $Obj.points.max(point => point[1]) - $Obj.y + 1
```

Both figures of a pair reach the same output state apart from their `id` and
`holes`, and their identical output masks compose to the output. `l9100`
names a single shape, as in `dataset.28bf18c6.json`, and the new tag `l8372`
names the space every panel leaves open. Every assignment uses `is`, and the
tags are bare words, so the dataset holds no quoted string. The
[README paragraph](../README.md#instruction-datasets) describes the
annotations and native snapshots in full.

`FIT` crops the composed canvas to the shared holes, which span the whole
panel in only one training pair; `EXACT` keeps the two-panel input canvas.
Neither frames one panel, so the solver needs another output canvas mode for
this puzzle, as **Open items** describes. On the training pairs, every output
crop sits at its correct panel position, and only the final framing differs.

The worker froze the model from the training pairs before extracting the test
pair and applied it without revision. Its offline checks passed for pair order
and grids, full-canvas masks and recomposition, unique instance names, native
input and whole-world output snapshots, and the loader, which includes the
file among all 33 JSON instruction datasets in filename order. The caller
independently replayed every training pair's snapshots on the accepted
runtime at `4b10586`, and again at `67fc69d` after NUC 95, and compared its
grids with the puzzle's training pairs; these are offline checks, not a
live-model result. The puzzle ID was added once to the
reporting list in [`arc.yml`](../../.github/workflows/arc.yml); no workflow
was dispatched. No hint was given and no NUC was requested for the dataset,
so it selected no proposal strategy.

Every form the dataset uses was already in the
[dataset grammar](../arc.ebnf), which still derives every program in
`src/dataset` and needs each of its forms, so the grammar did not change.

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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, holes: list):
obje25bf2e9e53d is Obj(x=0, y=0, width=3, height=3, orientation=0, volume=7, holes=[[0, 0], [0, 1]])
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 12 input and 12 output snapshots of the 6 pairs replay, each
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l9100', holes: list):
```

No implementation passes `tag`, so every instance takes the default and its
input state still has the tag `l9100`. Offline, with the accepted runtime at
`82fd893` (last runtime change `28eb973`), all 12 input and 12 output
snapshots of the 6 pairs replay unchanged, and the declarations,
implementations, grids, masks, and instance names are unchanged. The
[dataset grammar](../arc.ebnf) now derives the default. The default keeps its
quotes: accepted Nucleoid takes only a literal as a parameter default and
rejects the bare `tag: str = l9100` with `SyntaxError`, so a quote-free
spelling would need a NUC.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind instead of tag

On 24-Nov-2026, at the user's request, the property that names the object's
geometry is called `kind` instead of `tag`. It acts as a child class that the
rules assign declaratively, since Nucleoid never converts an instance to
another class. The class takes `kind: str = 'l9100'` and stores it with
`this.kind is kind`, and its rules move instances to the kind `l8372` with
`$Obj.kind is`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 12 input and 12 output snapshots of the 6 pairs replay
unchanged apart from that key, and the old and new datasets replay alike. The
dataset differs from the old one only in its 28 uses of the name, byte for
byte.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

## Quote-free NUC

After the run, the invocation listed every quote in the datasets at `HEAD`
and in this dataset, 15 in all, none of them in this dataset, and checked
each bare spelling on the accepted runtime at `4b10586`. The tag of
`dataset.dae9d2b5.json`, `this.tag = 'l9100'`, reads the same as
`this.tag is l9100`, and the four object keys of the `fill_color` rule of
`dataset.27a28665.json` read the same bare; replaying those datasets with
the respellings reproduced every snapshot. The ten keyword arguments of
`dataset.27a28665.json`, such as `tag='l4262'`, raised
`ReferenceError: l4262 is not defined` bare, and no accepted, Draft or
Rejected NUC wrote them without quotes.

The invocation therefore prepared a quote-free NUC, drafted as NUC 95
*Keyword Argument Words*, a Syntax enhancement in single mode, in an
isolated candidate: a keyword argument whose value is one identifier reads
as a word under the word rule of [NUC 93](../../docs/nuc-0093.md). The user
authorized an empty-history genesis policy for its strategy trial, and the
selector chose `reuse_first`, the cold-start first arm; the proposer reused
the word marking of NUC 93 and [NUC 94](../../docs/nuc-0094.md).

Before the candidate was frozen, the pull ahead of its Rust improvement
pass brought in `67fc69d`, which accepted another session's
[NUC 95 Item Words](../../docs/nuc-0095.md): inside an `is` value, the
`name=value` arguments of bare-name calls are words. Every keyword-argument
quote here sits in such a call, as in
`obj3fc7d6382a47 is Obj(x=0, y=0, width=3, height=3, orientation=0, tag='l4262')`,
and on the accepted runtime at `67fc69d` the bare spelling reproduces every
snapshot of `dataset.27a28665.json`. No quote was left without a bare
spelling, so the draft was withdrawn before evaluation and never integrated,
and its number belongs to Item Words. Its strategy trial was never
evaluated, so learning was unscored: no reward and no checkpoint, and the
genesis remains the retained head.

### Kind guards and unknown use case

On 27-Nov-2026, at the user's request, every instruction dataset took the
pattern of `dataset.27a28665.json`. The class default is now
`kind: str = 'default'`, which names no geometry, and every implementation
passes its object's kind, here `kind=l9100`, the old default. Every rule now
transforms only that kind:

```nuc
if $Obj.kind@first is l9100:
    $Obj.kind is l8372
    $Obj.points is $Obj.holes.filter(hole => all figure in Obj.filter(other => other.kind@first is l9100): figure.holes.includes(hole))
    $Obj.fill_color is 2
    $Obj.x is $Obj.points.min(point => point[0])
    $Obj.y is $Obj.points.min(point => point[1])
    $Obj.width is $Obj.points.max(point => point[0]) - $Obj.x + 1
    $Obj.height is $Obj.points.max(point => point[1]) - $Obj.y + 1
    $Obj.volume is $Obj.points.length
```

The guards read the input kind with `@first`, because the rules change the kind,
so a guard still holds after the change. Rules that share a guard sit in one
`if` block, because a class-level `if` replaces an earlier one with the same
condition text. An object of any other kind, `unknown`, `default`, or an
invented one, matches no rule and keeps its input state, so the dataset needs no
rule of its own for it.

Its `points` rule now intersects only the figures whose input kind is `l9100`,
so an `unknown` object in the same grid leaves the known figures' points alone,
and the statements of its block run in order. Its existing instances keep the
six older keys from `input_x` to `output_orientation`, while the use case has
the six standard keys.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 3 by 3 object of 7 cells in color 9 at x 0, y 0 on a 3 by 6 canvas, at
orientation 0, constructed as `obj19bf1ed26969 is Obj(x=0, y=0, width=3,
height=3, orientation=0, volume=7, kind=unknown, holes=[[1, 0], [1, 2]])`. Its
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
`obje25bf2e9e53d` is now `oe25bf2e9e53d`. Class references read `$Object`, and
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
`oe25bf2e9e53d is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=7, holes=[[0, 0], [0, 1]])`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Kinds never change

On 27-Nov-2026, at the user's request, no rule changes `kind` any more. The
statement `$Object.kind is l8372` left the `if $Object.kind is l9100:` block, so
each figure keeps its input kind, `l9100`, in its output state, and the guard
reads the live kind, which never changes. Its guard and the filter of its
`points` rule read the live kind instead of `@first`, as
`if $Object.kind is l9100:` and `Object.filter(other => other.kind is l9100)`,
because no figure turns `l8372` any more. The rules now read:

```nuc
if $Object.kind is l9100:
    $Object.points is $Object.holes.filter(hole => all figure in Object.filter(other => other.kind is l9100): figure.holes.includes(hole))
    $Object.fill_color is 2
    $Object.x is $Object.points.min(point => point[0])
    $Object.y is $Object.points.min(point => point[1])
    $Object.width is $Object.points.max(point => point[0]) - $Object.x + 1
    $Object.height is $Object.points.max(point => point[1]) - $Object.y + 1
    $Object.volume is $Object.points.length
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
describes, held one object of kind `unknown`, `o19bf1ed26969`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 5 training pairs and its test pair, with 12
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
`oe25bf2e9e53d is Object(grid=[[0, 9, 9], [0, 9, 9], [9, 9, 9]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=7, holes=[[0, 0], [0, 1]])`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 12 implementations gained `grid`, and every snapshot replays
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
if any cell in $Object.grid.flat(): any other in $Object.grid.flat(): cell is not 0 and other is not 0 and cell is not other:
    throw 'Object grid {{$Object.grid}} contains more than one color'
```

It holds every panel figure to one color: the class has no color to compare
with, so two nested quantifiers of [NUC 62](../../docs/nuc-0062.md) ask whether
two of its nonzero cells differ. Each panel holds one figure of one color,
whose empty cells the rules compare. A panel figure whose grid holds two colors
runs the body,
`throw 'Object grid {{$Object.grid}} contains more than one color'`, and stops
the run. Every panel figure of the dataset is one color, so the rule throws for
none of them, and every snapshot is unchanged. An offline replay with the rule
in place reproduced all 12 stored output states. The first training
implementation with its first nonzero cell recolored to 5 stops the program
with `Object grid [[0,5,9],[0,9,9],[9,9,9]] contains more than one color`,
along with the line and column of that implementation. The rule also held when
every object of every pair was moved one cell right and down and turned a
quarter turn, as synthesis does, and encoded from its own cells. The
[dataset grammar](../arc.ebnf) already derived it. The message and the class
default `'default'` are the dataset's only quotes; its spaces and braces leave
no bare-word spelling, so no quote-free NUC was started.
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

On 22-Dec-2026, validation changed to require each figure to leave at
least one hole for the intersection. The exception reports the figure's
ID without printing or inspecting its pixels.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rule was removed:

```nuc
if $Object.holes.length is 0:
    throw 'Figure {{$Object.id}} must leave at least one hole in its panel'
```

It guarded nothing the rules need. The rules intersect the two figures'
`holes`, and a figure without a hole only empties that intersection, as two
figures with no hole in common do, a case the rule never caught. In an offline
probe, two figures with holes but none in common ran without an error, with
and without the rule, and ended with `points` `[]` and `volume` 0. The
declarations now open with the first transformation rule, and the class
default `'default'` is the dataset's only quote. No other rule,
implementation, mask or stored state changed: an offline replay without the
rule reproduced the stored input and output states of all 12 instances. The
[dataset grammar](../arc.ebnf) is unchanged, because every form in it still
has a dataset that uses it, and [`dataset.pdf`](../dataset.pdf) was
regenerated. No solver run has measured this version, so its difference is
unknown, not zero.

## Runs

| Date | Command | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 9-Nov-2026 07:27 UTC | `bun start fafffa47` | Accepted runtime at `4b10586` (last runtime change `f463d94`), local | 1, a failed run | Unknown: `Nucleoid execution failed: ReferenceError: Obj is not defined (line 11, column 1)` in the analysis stage | 62.6s |

The run was `bun start fafffa47` from `arc/`, run once by `/arc-purposal`
with a 30-minute limit and `NUCLEOID_EXECUTABLE` unset, after
`bun install --frozen-lockfile` reported no changes. It used the primary
checkout's debug runtime (`nucleoid 1.0.0`), built with `cargo build` at
`4b10586`, and the committed solver at `4b10586` with only its default puzzle
changed from `74dd1130` to `fafffa47`. `bun run typecheck` and `bun run lint`
pass with that default.

The solver stopped in its analysis stage, at the first training instance's
input state: `analyzer.value` runs `declarations[0]` alone with the
instance's implementation, and the declarations the model returned held the
dataset's three leading comment lines as their own first element, so the
program declared no class and its constructor line raised
`ReferenceError: Obj is not defined`. The process exited with status 1 after
62.6 seconds by the runner's clock, before any prediction, so its difference
from the expected output is unknown, not zero, and it wrote no
`logs/fafffa47.log.json`. No commit reached the primary checkout during the
run. The invocation authorizes one run, so none was repeated.

## Open items

- **No scored run of this invocation.** Its only run failed before any
  prediction. `agentic` has been scored on the puzzle since, as the next item
  reports.
- **Output canvas (suggested solver change).** Each output is one panel, the
  input's width and half its height, but `FIT` crops to the painted cells
  and `EXACT` keeps the input canvas. A third `output_canvas` mode would crop
  or pad the composed canvas from the top-left to a size the declarations
  derive, such as `canvas_width` by `canvas_height / 2`: in
  `src/lib/Matrix.ts` (`frame`), `src/app.ts`, `src/visualizer.ts`
  (`state`), `src/analyzer.ts`, and the README. It rests on the training
  pairs alone.
  - Since 25-Dec-2026 `agentic` crops the expected output and the result to
    their nonzero cells before it compares them, both for the score and in
    the `output_mismatch` check of the training pairs. An empty edge no
    longer costs a match there or keeps that check open. The composed canvas
    is unchanged, and `static` still compares whole grids. Four local runs of
    `agentic` on 26-Dec-2026 (UTC) all matched and needed no `override`.
- **Class declarations outside `declarations[0]` (suggested solver change).**
  `analyzer.value` (`src/analyzer.ts`) and `visualizer.value`
  (`src/visualizer.ts`) build input states from `declarations[0]` alone, so
  a model response that splits leading comments from the class leaves the
  class undeclared, as in this run. Validating the `declarations` response
  before running it, for example by requiring `declarations[0]` to declare
  every class and answering otherwise with a JSON error code within the retry
  budget, would keep that error visible and recoverable.
- **Instance fields and comments.** The dataset keeps the six position and
  orientation fields and the `#` comments that the arc-dataset profile and
  the README require, as `dataset.dae9d2b5.json` does. The other datasets
  dropped the fields in `d0e3eeda` (*Refine ARC few-shot prompts*) and their
  comments in `ac49bb38` (*Expose object dimensions to ARC visualizer*). No
  solver call receives the six fields, so they change no prompt, but the
  comments in `declarations` and `implementation` reach the model. Which
  format the datasets keep is a decision for the user.
- **README canvas list.** The README sentence that lists the `FIT` datasets
  names neither `dataset.dae9d2b5.json` nor `dataset.fafffa47.json`.
- **Quotes.** This dataset holds none. The 15 quotes of other datasets all
  have bare spellings on the accepted runtime at `67fc69d` and wait for a
  later invocation to respell them: `this.tag = 'l9100'` in
  `dataset.dae9d2b5.json` as `this.tag is l9100`, and in
  `dataset.27a28665.json` the four `fill_color` keys, such as `'l4262': 1`
  as `l4262: 1`, and the ten keyword arguments, such as `tag='l4262'` as
  `tag=l4262`.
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
  - Since 22-Dec-2026 twelve of the 34 datasets have a validation rule, not
    this one, and the others have none, so a run's few-shot context shows one
    only where a transformation depends on an assumption, and the model may
    write its own. The solver catches a thrown error in learning and
    prediction, where the attempt fails and retries, and in synthesis, where
    it does not retry: a rule that a moved and turned copy breaks, for example
    because the model encodes the copy inconsistently, drops that synthesized
    pair, and synthesis continues with the next one.
