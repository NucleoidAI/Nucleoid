# Dataset e9afcf9a

[Dataset](../../dataset/dataset.e9afcf9a.json),
[progress record](../ARC-NUC-e9afcf9a.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.e9afcf9a.json` annotates the two original training pairs from
`data\training\e9afcf9a.json`, in order, followed by its test pair, six bar
instances in total, two per pair. Every input and output retains its original 2
by 6 canvas, 2 rows of 6 columns, with its colors and positions, and no grid has
a zero cell. Each input is two horizontal bars, one on top of the other, each 6
cells of one color, one row tall and as wide as the canvas: color 3 over color 9
and 4 over 8 in the training pairs, and 6 over 2 in the test pair. Each object
is one bar, the figure seen first, listed from top to bottom. Each output weaves
the two bars into a checkerboard of their two colors that fills the canvas: each
bar keeps its cells in its own row in every other column, starting with the left
column, and moves its cells in the columns between them into the other bar's
row, so the two colors alternate along every row and down every column, and the
top-left cell keeps the top bar's color. Each bar therefore becomes one color of
the checkerboard, the cells whose row plus column has the parity of the bar's
own row, even for the top bar and odd for the bottom bar, and keeps its color
and its 6 cells. The training pairs alone also fit reading the whole grid as one
two-color mosaic that becomes a checkerboard, and as six columns, every other
one turned upside down; the rules take the two bars instead, the figures seen
first, each of which keeps its color and cell count while its cells move, and
the columns would be finer objects than the bars, choices fixed from the
training pairs before the test pair was read. The class takes the optional
`kind` first, then `x`, `y`, `width`, `height`, `orientation`, and `volume`, in
that order, where `width` and `height` are the column and row counts of the
bar's box, the nonzero bounding box of its input mask, and `volume` the number
of its nonzero cells, 6, 1, and 6 for every bar. It takes no descriptive
property, with no color, parts list, or canvas size, because the rules need
none: the bar's color travels in its masks, and its share of the checkerboard
follows from its row. Each implementation passes `kind=l3058` first and
`width=6, height=1` right after `y`, such as
`kind=l3058, x=0, y=1, width=6, height=1, orientation=90, volume=6` for the
bottom bar of the first training input. One class-level conditional,
`if $Object.kind is l3058:`, selects the bars by their kind with the comparison
`is` of [NUC 86](../../../docs/nuc-0086.md), so an object of any other kind is
left alone, and its body holds four rules that turn every bar into its share of
the checkerboard. The condition reads the live kind, which never changes,
because no rule assigns `kind`, so each bar keeps its input kind in its output.
The four rules share one body because separate `if` rules with the same
condition replace each other: four of them would leave only the last, which
moves `y` alone. `$Object.orientation is 0` marks the share as a pattern that
points no way, and `$Object.parity is $Object.y@first % 2` introduces `parity`,
which is absent before the rules run: the parity of the bar's input row, 0 for
the top bar and 1 for the bottom bar, and so of row plus column on every cell
the bar fills, anchored with `@first` because another rule moves `y`.
`$Object.height is canvas_height` grows the bar from one row to the canvas's
two, reading the canvas's height from the solver's `canvas_height`, as
`dataset.a85d4709.json` reads `canvas_width`, and `$Object.y is 0` moves its box
to the top row, which changes `y` for every bottom bar. The rules leave `x` and
`width` unchanged, because the checkerboard spans the bars' six columns. Each
bar's share depends only on its own row and the canvas, so no population
operation appears: the two shares interlock because the bars lie in rows of
different parity, not because a rule compares them. The two bars fill the canvas
in every pair, so the training pairs alone also fit a checkerboard over only the
rows the bars cover; the rules cover the canvas instead, a choice fixed from the
training pairs before the test pair was read. The four rules read only
constants, the canvas, and the fixed `@first` anchor of `y`, so they give the
same states in reverse order, in either instance order, and when the conditional
is declared after the instances. They create no other property, so each output
state adds only `parity` to its input state's keys, keeps its input kind, its
`orientation` becomes 0, its `height` turns 2, and its `y` turns 0. Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and output
snapshots are captured with all of the same pair's implementations together,
followed by `Object[:]`. Kinds identify the geometry: `l3058` is a horizontal
bar, as in `dataset.25d8a9c8.json`, which each bar keeps as the kind of its
share of the checkerboard, the cells of its box whose row plus column, counted
from the canvas's top-left corner, has the parity `parity`, so they alternate
along each row and down each column. A kind that no rule names, such as the
default `default` of an implementation that leaves out `kind`, or an invented
one, is left alone; the default applies to no pair. Input masks retain each
pair's full-size 2 by 6 input canvas and output masks the complete 2 by 6
output, each padded with `0` outside its bar or its share of the checkerboard;
merging them reproduces each pair's input and output. Each share's output mask
has its nonzero bounding-box origin at 0 and 0, equal to
`output_value.x`/`output_value.y`, and
`output_value.width`/`output_value.height`, 6 and 2, equal its size, the whole
canvas. `output_canvas` is `EXACT` because each output keeps its input's 2 by 6
canvas; with no zero cell in any output, `FIT` would frame the same grids.
Orientation is 90 in every input state, because each bar is a straight
horizontal line without a head, and 0 in every output state, because each share
of the checkerboard is a two-row pattern that points no way. The two shares of a
pair are mirror images of each other, but no turn carries one onto the other,
since a half turn leaves each of them unchanged and a quarter turn stands it
upright, so `parity`, not `orientation`, tells them apart. The test pair follows
the training pairs at the same level and is annotated by the same rules.
