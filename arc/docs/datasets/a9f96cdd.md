# Dataset a9f96cdd

[Dataset](../../dataset/dataset.a9f96cdd.json),
[progress record](../ARC-NUC-a9f96cdd.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.a9f96cdd.json` annotates the four original training pairs from
`data\training\a9f96cdd.json`, in order, followed by its test pair, five
point instances in total, one per pair. Every input and output retains its
original 3 by 5 canvas, 3 rows of 5 columns, with its colors, positions, and
zero cells. Each input holds a single color-2 point on a
background of zero cells: in the second column of the middle row, at the
right end of the bottom row, in the middle of the top row, and in the fourth
column of the middle row in the training pairs, and at the right end of the
middle row in the test pair. Each output replaces the point with its
four diagonal neighbors, the
corners of the 3 by 3 box centered on it, each in a color of its own: 3 at the
top left, 6 at the top right, 8 at the bottom left, and 7 at the bottom right,
while the point's own cell turns 0. Corners that would fall outside the canvas
are cut off: all four remain in the first and fourth training pairs, only the
top-left corner in the second, whose point sits in the canvas's bottom-right
corner, the two bottom corners in the third, whose point sits on the top row,
and the two left corners in the test pair, whose point sits on the right edge.
Each object is therefore the input's color-2 figure, the figure seen first, a
single point, which becomes the ring of its remaining
corners: every corner's position and color follow from
the point and the canvas alone, and no corner exists in the input, so no
corner is an object of its own. The figure's box is the bounding box of the
corners that remain, not the 3 by 3 box clamped to the canvas: the third
training point lies on the top row, so the clamped box would start at that
row, which holds no corner, while its corners lie only in the row below. The
class takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, and `volume`, where `width` and `height` are the column and
row counts of the object's box and `volume` the number of its nonzero cells,
each 1, and no descriptive property, with no color or canvas
size: every object has color 2, which the rules never read.
Each implementation passes `kind=l7544` first and `width=1, height=1`
right after `y`, such as
`kind=l7544, x=1, y=1, width=1, height=1, orientation=0, volume=1` for the
first training input, so no instance takes the default.
One class-level `if`, `if $Object.kind is l7544:`, selects the points
and holds six rules that turn every point into its figure. Its condition reads
the live kind, which never changes, because no rule assigns `kind`, so each
point keeps its input kind in its output, and the rules
share one `if` because separate `if` rules with the same condition text
replace each other, so separate guards would give every instance, which the
solver creates after the rules, only the last rule.
`$Object.corner_colors is [[3, 6], [8, 7]]` introduces `corner_colors`, which is
absent before the rules run: the corners' colors as they lie around the
point, the top row's left and right corners first and then the bottom row's.
Four of the other rules move the box onto the remaining corners. `x` becomes
`min of [$Object.x@first - 1, $Object.x@first + 1].filter(column => column >= 0 and column < canvas_width)`,
the leftmost of the two corner columns, one left and one right of the point,
that lie on the canvas, reading the canvas's width from the solver's
`canvas_width`, as `dataset.a85d4709.json` does; `y` becomes the topmost of
the two corner rows, one above and one below the point, that lie on the
canvas, filtered the same way with `canvas_height`. `width` becomes the
`max of` the same filtered columns minus the new `x`, plus one, and `height`
the `max of` the same filtered rows minus the new `y`, plus one, so the box
ends at the rightmost corner column and the bottommost corner row on the
canvas. The `if` body runs its rules in order for each point, so these two
follow the rules that set the new `x` and `y`. The `@first` anchors read the
point's input column and row, because
the rules move `x` and `y`. The higher-order `filter` keeps the corners'
columns and rows that lie on the canvas, and `min of` and `max of` take the
ends of what it keeps. The filtered list is written out in each rule that
uses it rather than stored, because a property such as `$Object.columns`, read
by `$Object.x is min of $Object.columns` while it reads `$Object.x@first`, raises
`TypeError("Circular Dependency")` in the accepted runtime. The last rule,
`$Object.volume`, multiplies the `length` of the same filtered columns by that of
the filtered rows, one cell for each corner on the canvas: 4, 1, 2, and 4 in
the training pairs and 2 in the test pair. Each figure
depends only on its own point and the canvas, and every pair holds one object,
so no population operation appears. The training pairs alone also fit
clipping at fixed rows and columns, because every canvas is 3 by 5; the rules
read `canvas_width` and `canvas_height` instead, a choice fixed from the
training pairs before the test pair was read. The guard selects no object of
another kind, so an object that keeps the default `default`, or takes an
invented kind such as `l5555`, is left unchanged: its output state equals its
input state, and the rules raise no error. The rules
create no other property, so each point's output state adds only
`corner_colors` to its input state's keys, keeps its input kind, its
`volume` counts the remaining corners, and its `x`, `y`, `width`, and
`height` become
the remaining corners' box: origin 0 and 0, 3 columns by 3 rows, in the first
training pair; 3 and 1, 1 column by 1 row, in the second; 1 and 1, 3 columns
by 1 row, in the third; 2 and 0, 3 columns by 3 rows, in the fourth; and 3
and 0, 1 column by 3 rows, in the test pair. The rules give the same states
when they are declared after the instances, but not with the body's rules in
reverse order, since the `width` and `height` rules read the new `x` and `y`.
Native
snapshots start with the pair's `canvas_width` and `canvas_height`, and
output snapshots are captured with all of the same pair's implementations
together, followed by `Object[:]`. Kinds identify the geometry: `l7544` is a
single point, as in `dataset.0ca9ddb6.json`, `dataset.d037b0a7.json`, and
`dataset.a85d4709.json`, which each point keeps as the kind of its figure,
the four corners of a 3 by 3 box around its empty center, in the colors of
`corner_colors`. Input masks retain each pair's full-size 3 by 5 input canvas,
padded with `0` outside the point, and output masks the complete 3 by 5
output, padded with `0` outside the remaining corners; merging them
reproduces each pair's input and output. `output_value.x` and `output_value.y`
record the figure's nonzero bounding-box origin, and
`output_value.width`/`output_value.height` equal its size, so the solver
places each crop without a negative offset or a grown canvas.
`output_canvas` is `EXACT` because each output keeps its input's 3 by 5
canvas, while `FIT` would crop every output to its corners, such as the
single cell of the second training output. Orientation is 0 in both states
because the point is symmetric and the figure is not turned: its corner
colors keep their places on the canvas in every pair, so `corner_colors`, not
`orientation`, records them. The test pair follows the training pairs at the
same level and is annotated by the same rules.
