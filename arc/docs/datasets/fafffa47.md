# Dataset fafffa47

[Dataset](../../dataset/dataset.fafffa47.json),
[progress record](../ARC-NUC-fafffa47.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.fafffa47.json` annotates the five exact original training pairs from
`data\training\fafffa47.json`, in order, followed by its test pair at the same
level, in the single canonical `dataset\dataset.fafffa47.json`, twelve whole
panel-figure instances in total, two per pair. Every input retains its original
6 by 3 canvas, 6 rows of 3 columns, and every output its original 3 by 3 canvas,
with their colors, positions, and zero cells. Each input shows two equal 3 by 3
panels stacked vertically, a color-9 figure in the top half of the canvas and a
color-1 figure in the bottom half; each object is the whole figure of one panel,
including disconnected pieces, as in the bottom figures of the second and third
training pairs, and zero cells are background. Each output is one panel: it lays
the two panels over each other at matching panel coordinates and paints color 2
every cell that both leave empty, the complement of the figures' union, while
every other cell is 0. The panels' colors do not matter, only which cells each
panel leaves empty. The big-picture formulation of `dataset.dae9d2b5.json`,
which registers its two panel figures and lets the solver compose their union
from each figure's own mask, falls short here: merging masks only adds nonzero
cells, so no composition of the figures' masks gives the cells that neither
covers. Each figure therefore carries the empty space of its panel, read as a
stencil whose holes are its empty cells, and the output is the overlap of the
two stencils' holes, the cells through which both panels are open. The class
takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, and `volume`, where `width` and `height` are the column and row
counts of the figure's box, the nonzero bounding box of its input mask, and
`volume` the number of its nonzero cells, then `holes`, the `[column, row]`
cells of its panel that the figure leaves empty, counted from the panel's
top-left corner in reading order, as a list, such as `[[0, 0], [0, 1]]` for the
top figure of the first training input. It takes no color, cell list, panel
index, or canvas size. The figure boxes are 3 by 3, rows by columns, except the
bottom figures of the third and fifth training pairs, 2 by 3 at `y` 4, and the
top figure of the fifth, 3 by 2 at `x` 1; each implementation passes `width` and
`height` right after `y`. Every implementation passes its figure's kind as a
bare word, `kind=l9100`, so no instance takes the default. The figures' own
cells would serve as well only if a rule could list a panel's cells, and
accepted Nucleoid has no integer range: `range`, `Array`, and `Object` are
undefined, lists have no `keys` or `entries`, and `map` passes its callback no
index. The empty cells are therefore the input property. One class-level
conditional, `if $Object.kind is l9100:`, selects the panel figures by their
kind with the comparison `is` of [NUC 86](../../../docs/nuc-0086.md), so an
object of any other kind is left alone, and its body holds the seven rules in
this order; the condition reads the live kind, which never changes, because no
rule assigns `kind`, so each figure keeps its input kind in its output. The
seven rules share one body because separate `if` rules with the same condition
replace each other: seven of them would leave only the last,
`$Object.volume is $Object.points.length`, with no `points` to count. One rule
introduces `points`, which is absent before the rules run, as
`$Object.holes.filter(hole => all figure in Object.filter(other => other.kind is l9100): figure.holes.includes(hole))`:
the holes of the figure's own panel that every panel figure's panel also has,
read with the quantifier `all` of [NUC 62](../../../docs/nuc-0062.md) over the
class's population filtered to the panel figures, and with `includes`, which
matches `[column, row]` lists by the deep equality of
[NUC 61](../../../docs/nuc-0061.md). The filter reads the live kind as well. One
rule introduces `fill_color` as 2, and four rewrite the box to the bounding box
of `points` with the list extremes of [NUC 69](../../../docs/nuc-0069.md):
`$Object.points.min(point => point[0])` gives `x` and
`$Object.points.min(point => point[1])` gives `y`, while
`$Object.points.max(point => point[0]) - $Object.x + 1` and
`$Object.points.max(point => point[1]) - $Object.y + 1` give `width` and
`height`, the box's column and row counts, and the last rule,
`$Object.volume is $Object.points.length`, counts the shared empty cells. Both
figures of a pair thus reach the same output state apart from their `id` and
`holes`: each becomes the shared empty space, and their identical masks compose
to the output. The `points` rule reads the holes of every panel figure, so it
needs the whole world, while objects of any other kind take no part in it:
without the filter, an object of another kind beside the two figures, such as a
ring of eight cells whose panel is empty only at its center, would share no hole
with them and leave their `points` empty and their boxes `null`. The rules give
the same states in either instance order and with the conditional declared after
the instances. The body runs its rules in order, and the rules for `x`, `y`,
`width`, `height`, and `volume` read the `points`, `x`, and `y` that the rules
before them set, so the rules keep their order; in reverse order they would read
those properties before the body sets them, and most states would differ. They
leave `orientation` and `holes` unchanged and create no other property, so each
output state adds `points` and `fill_color` to its input state's keys. Native
snapshots start with the pair's `canvas_width` and `canvas_height`. For each
input state, run the class and one implementation. For output states, run the
class, all declarations and both implementations, then `Object[:]`. Kinds
identify the geometry: `l9100` is a single shape, as in `dataset.28bf18c6.json`
and `dataset.dae9d2b5.json`, which each figure keeps when it becomes the empty
space that every panel shares, the cells listed in `points`. A kind that no rule
names, such as the default `default` of an implementation that leaves out
`kind`, or an invented one, is left alone; the default applies to no pair. Input
masks retain each pair's full-size 6 by 3 input canvas and output masks the
complete 3 by 3 output, padded with `0` outside the figure or the shared empty
space; the two figures of a pair share one output mask, and merging the masks
reproduces each pair's input and output. The six pairs keep the older instance
fields `input_x` through `output_orientation`, which most datasets leave out.
Their `output_x`/`output_y` fields record the shared space's nonzero
bounding-box origin, 0 and 0 except 1 and 0 in the second training pair and 0
and 1 in the test pair, equal to `output_value.x`/`output_value.y`, and the
output states' `width` and `height` are its box, 2 by 1, 3 by 1, 3 by 3, 3 by 2,
and 1 by 3, rows by columns, in the training pairs. `output_canvas` is `FIT`,
because each output is one panel, smaller than the two-panel input canvas that
`EXACT` keeps, and `FIT` frames the third training output exactly. It crops the
composed canvas to the shared space, though, which spans the panel only in that
pair; the other four training outputs keep empty border rows or columns, which
neither mode retains. The solver places every output crop at its output
position, so the top half of its composed canvas equals every training output,
but no current mode frames the canvas to one panel. Orientation is 0 in both
states for every object. Every figure is a pattern, neither a line, a corner,
nor a chevron, and every training output's shared space reads 0 as well: a
vertical two-cell line without a head in the first pair, and scattered cells or
a pattern in the others. No rule sets `orientation`. The test output's two cells
touch only at a corner, a line that falls to the right, which the shape
convention reads as 135; the rules, fixed from training outputs that all read 0,
do not turn it, so its output state keeps 0. The declarations write their
assignments with `is` and their kinds as bare words, with no quoted string, and
the implementations pass bare kinds, so the class default `'default'` is the
dataset's only quote. The test pair follows the training pairs at the same level
and is annotated by the same rules.
