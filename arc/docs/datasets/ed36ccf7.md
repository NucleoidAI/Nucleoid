# Dataset ed36ccf7

[Dataset](../../dataset/dataset.ed36ccf7.json),
[progress record](../ARC-NUC-ed36ccf7.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.ed36ccf7.json` annotates the four original training pairs from
`data\training\ed36ccf7.json`, in order, followed by its test pair, five pattern
instances in total, one per pair. Every input and output retains its original 3
by 3 canvas, colors, positions, and zero cells. Each input holds one pattern of
a single color on a background of zero cells: 7 cells of color 9, 5 of color 6,
5 of color 9, and 5 of color 2 in the training pairs, and 3 of color 5 in the
test pair. Each object is that whole pattern, the figure seen first, whether or
not its cells touch: the second training pattern is two bars, the fourth a lone
corner cell and a hook of four cells, and the test pattern a single cell that
touches a two-cell bar only at a corner. Each output turns the whole grid a
quarter turn counterclockwise, so the cell in row r and column c moves to row 2
- c and column r: the right column becomes the top row, the top row becomes the
left column, read from the bottom up, and every color keeps its cell count. The
counterclockwise quarter turn is the only one of the square's eight turns and
mirrors, the identity included, that reproduces every training pair: the third
training pattern, an L symmetric across its main diagonal, also fits a
top-bottom mirror, but the other three pairs fit only the quarter turn. The
pattern turns as one, so each grid holds one object; the same rules would turn
each separate piece as well. The class takes the optional `kind` first, then
`x`, `y`, `width`, `height`, `orientation`, and `volume`, with no color, parts
list, canvas size, or matrix of cells: the pattern's cells travel in its masks,
its turn is its orientation, and the rules read the canvas's width from the
solver's `canvas_width`. `width` and `height` are the column and row counts of
the pattern's box, the nonzero bounding box of its input mask, 3 and 3 for every
training pattern and 3 and 2 for the test pattern, and `volume` is the number of
the pattern's cells; each implementation passes `width` and `height` right after
`y`, such as `width=3, height=3` for the first training input. Every
implementation passes its pattern's kind as a bare word, `kind=l9100`, so no
instance takes the default. Every training pattern's box spans its canvas, 3 by
3 from the origin, 0 and 0, before and after the turn, so the training pairs
alone also fit turning the pattern in place, with `orientation` alone, as
`dataset.3c9b0459.json` states its half turn. The rules turn it about the canvas
center instead, as `dataset.6150a2bd.json` turns its block a half turn, a choice
fixed from the training pairs before the test pair was read: unlike the mosaics
of `dataset.3c9b0459.json` and `dataset.74dd1130.json`, which have no zero cell
and always fill their canvases, these patterns lie on a background, so their
boxes need not span the canvas, and a turn of the whole grid carries a box that
does not span it to a new place. One class-level conditional,
`if $Object.kind is l9100:`, selects the patterns by their kind with the
comparison `is` of [NUC 86](../../../docs/nuc-0086.md), so an object of any
other kind is left alone, and its body holds three rules that read the pattern's
input state with `@first` anchors; no rule changes `kind`, so the condition
reads it without one. The three rules share one body because separate `if` rules
with the same condition replace each other: three of them would leave only the
last, which moves `y` alone. `($Object.orientation@first + 270) % 360` gives
`orientation`, because a counterclockwise quarter turn is 270 degrees clockwise,
as `dataset.6150a2bd.json` adds 180 for its half turn. `$Object.y@first` gives
`x`, because the box's top row becomes the turned box's left column.
`canvas_width - $Object.x@first - $Object.width@first` gives `y`, because the
box's right column becomes the turned box's top row, as far below the top edge
as the box was left of the right edge; the box's height is not needed. The rules
leave `width` and `height` unchanged, because a quarter turn changes the
pattern's orientation, not its size: they remain the column and row counts of
the pattern's own box, and the 270 degrees that the turn adds to `orientation`
say that the turned box is `height` columns wide and `width` rows tall. The test
pattern's box starts one row down and is 3 columns wide and 2 rows tall; the
turn carries it to a box 2 columns wide and 3 rows tall that starts one column
right, which the turn in place, keeping the input origin, would not reproduce,
while its output state keeps `width` 3 and `height` 2. The `x` and `y` rules
each read the other coordinate's first value. As separate class-level rules they
would form a class cycle made only of fixed anchors:
[NUC 55](../../../docs/nuc-0055.md) exempts only a rule's own fixed anchor from
the circular-dependency check, so the runtime rejected such a cycle with
`TypeError("Circular Dependency")` until [NUC 85](../../../docs/nuc-0085.md),
Fixed Cross-Property Class Anchors, accepted every class cycle whose reads are
all fixed anchors of the same instance. The conditional's body runs its rules in
order, so there the anchors also keep the turn exact: with live reads, the `y`
rule would read the `x` that the rule before it has just set. Those anchors stay
tracked, so the rules read plain `@first` anchors and need no `.value` snapshot,
and they give the same states in reverse order and whether the conditional is
declared before or after the instances. Each training grid holds a single
pattern and shows no relation between objects, so no population operation
appears. The rules create no property, so input and output states share the same
keys; they differ only in `orientation` in the training pairs, and also in `x`
and `y` in the test pair. Native snapshots start with the pair's `canvas_width`
and `canvas_height`, and output snapshots are captured with the pair's
implementation followed by `Object[:]`. The kind `l9100` is a single shape, as
in `dataset.28bf18c6.json`, `dataset.3c9b0459.json`, and
`dataset.6150a2bd.json`, in both states. A kind that no rule names, such as the
default `default` of an implementation that leaves out `kind`, or an invented
one, is left alone; the default applies to no pair. Input masks retain each
pair's full-size 3 by 3 input canvas and output masks the complete 3 by 3
output, with zero cells padded `0`; with one pattern per grid, each mask equals
its pair's grid, and merging them reproduces each pair's input and output. Each
output mask's nonzero bounding-box origin, 0 and 0 in the training pairs and 1
and 0 in the test pair, equals `output_value.x`/`output_value.y`.
`output_canvas` is `EXACT` because each output keeps its input's 3 by 3 canvas,
as a turn of the whole square grid does; every training output's pattern spans
its canvas, so `FIT` would frame the same training grids, but it would crop the
empty left column of the test output. Orientation is each pattern's direction,
and the quarter turn adds 270 to it. The third training pattern is a corner,
whose full bottom row and right column meet at the bottom-right vertex of its
box, so it points 135 in its input state and 45 in its output state, where its
top row and right column meet at the top-right vertex. Every other pattern is
neither a line, a corner, nor a chevron, so it is 0 in its input state and 270
in its output state. The test pair follows the training pairs at the same level
and is annotated by the same rules.
