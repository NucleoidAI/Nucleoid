# Dataset bbc9ae5d

[Dataset](../../dataset/dataset.bbc9ae5d.json),
[progress record](../ARC-NUC-bbc9ae5d.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.bbc9ae5d.json` annotates the five original training pairs from
`data\training\bbc9ae5d.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.bbc9ae5d.json`, six bar instances in total,
one per pair. Every input retains its original canvas of one row and 6, 8, 10,
or 12 columns, and every output its original canvas of as many columns and half
as many rows, cell for cell. Each input shows one bar, in one color, at its left
end. In the output it comes down as a staircase: the bar stays on top, and each
row below it is one cell longer than the row above.

The training pairs settle this. Of 2,377 formulas for the number of rows from
the columns and the bar's length, only half the columns fits all five, and of
599,004 ways to draw the rows, six give all five outputs. These six differ only
in what no pair shows: whether the left end moves out past the edge of the grid
as well, and whether a row that would pass the right edge ends there, ends the
figure, or widens the grid. The rules keep the left end and end such a row at
the edge, so the output's size follows from the grid alone, as in every pair.

Each object is that bar, the only figure in the input, so nothing finer is
needed. But its staircase is no rectangle, and a box and a volume do not tell it
from others: 7,744 figures share those of the second output. So the rules also
list how wide each row is, from the top down and counted from `x`, as `width`
is:

```nuc
$Object.height is canvas_width / 2
$Object.row_widths is (0..<$Object.height).map(row => min of [$Object.width@first + row, canvas_width - $Object.x])
$Object.width is max of $Object.row_widths
$Object.orientation is 0
$Object.volume is sum of $Object.row_widths
```

The number of rows is stated once, and the box and the volume follow from the
list, so they stay right where a row ends at the edge. `sum of` is a noun query
of [NUC 75](../../../docs/nuc-0075.md), like `max of`. `orientation` is stated
because a bar of two or more cells is a line at 90, while a staircase points
nowhere. The class and the last case, `if $Object.kind is unknown:`, are those
of `dataset.a3df8b1e.json`. `output_canvas` is `EXACT`: the composed canvas
starts as the input's single row and grows down to hold the staircase, as in
`dataset.8be77c9e.json`. The rules create `kind` and `row_widths`. They were
fixed from the training pairs before the test pair was read, and they annotate
it unchanged.

The dataset has no validation rule, because every bar in one row gets its
staircase wherever it lies. An odd number of columns has no whole half, so
Nucleoid refuses its range of rows. The solver's synthesized copies of the bars
of two or more cells stand upright, so they stay `unknown` and are not drawn,
while those of the two single cells get their staircases. Offline, of 454
descriptions of the training bars with one thing wrong, 131 still gave the right
output, 221 drew nothing, 36 could not be drawn, and 66 gave a wrong output.
`agentic` notices 308 of these 323 by measuring, but not the 15 that leave out
the width, the height, or the volume. All 11 ways to divide a training bar into
unbroken parts gave the right output, because the parts' rows together fill
those of the whole bar.
