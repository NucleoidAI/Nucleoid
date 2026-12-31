# Dataset 10fcaaa3

[Dataset](../../dataset/dataset.10fcaaa3.json),
[progress record](../ARC-NUC-10fcaaa3.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.10fcaaa3.json` annotates the four original training pairs from
`data\training\10fcaaa3.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.10fcaaa3.json`, nine cell instances in total,
1, 2, 2, and 1 in the training pairs and 3 in the test pair. Every input retains
its original canvas, 2 by 4, 3 by 4, 5 by 3, 4 by 4, and 6 by 5, rows by
columns, and every output its own, with twice as many of both, cell for cell.
Each input shows one to three single cells of one color. The output shows this
grid four times, two across and two down, and every empty cell that touches a
colored one at a corner has color 8.

The training pairs settle this. Of 4,096 ways to fill the four quarters with the
grid or a turn or mirror image of it, only four plain copies give the colored
cells of all outputs. Of 90,112 ways to surround those, one gives the rest: the
four corner places, except where a colored cell lies, found after the grid is
repeated, so that they reach across the seams but not around the outer edges.

The figures seen first are the colored cells, and the output repeats and
surrounds each of them, so each object is one cell. The whole grid falls short
as an object, because its box and volume do not say where its cells lie. The
class has no property beyond the standard ones, the masks and snapshots are as
in `dataset.46442a0e.json`, and `output_canvas` is `EXACT`. The first object is
`ofdbe861ca493 is Object(x=1, y=1, width=1, height=1, orientation=0, volume=1)`.
One `if $Object.kind is l7544:` draws a cell's copies and their corners:

```nuc
$Object.centers is (those row in 0..<2 * canvas_height, column in 0..<2 * canvas_width: column % canvas_width is $Object.x@first and row % canvas_height is $Object.y@first).map(cell => [cell.column, cell.row])
$Object.corners is (those row in 0..<2 * canvas_height, column in 0..<2 * canvas_width: (any center in $Object.centers: Math.abs(column - center[0]) is 1 and Math.abs(row - center[1]) is 1) and none point in Object: [column, row] in point.centers).map(cell => [cell.column, cell.row])
$Object.corner_color is 8
$Object.x is min of $Object.centers.concat($Object.corners)[:, 0]
$Object.y is min of $Object.centers.concat($Object.corners)[:, 1]
$Object.width is max of $Object.centers.concat($Object.corners)[:, 0] - $Object.x + 1
$Object.height is max of $Object.centers.concat($Object.corners)[:, 1] - $Object.y + 1
$Object.volume is $Object.centers.length + $Object.corners.length
```

`centers` holds the four places of the cell, the width and the height of the
grid apart, and `corners` every empty place that touches one of them at a
corner, both counted from the corner of the larger grid. `corner_color` is the
corners' color; the centers keep the cell's own. A place is empty when it is a
center of no object: in the second pair, a copy of one cell lies at a corner of
the other, across the seam. The box and `volume` measure both lists, because a
corner can fall outside the grid or on another cell. An empty place at the
corners of two cells is in the lists of both, as in the third and the test pair.

The rules create `kind`, `centers`, `corners`, and `corner_color`, and give the
same states in every order. They were fixed from the training pairs before the
test pair was read, and they annotate it unchanged. The composed canvas lacks
the blank last column of two outputs and the blank last row of one of them,
which the score crops too. No pair shows cells that touch within one grid or
differ in color; the rules keep them all and surround each where there is room.

The validation rule refuses an object that is not a single cell, because the
rules repeat and surround only the place that `x` and `y` name. Its message is
the dataset's only quote. Offline, it refused both divisions of a training grid
that join two cells, and one object for each cell gave the right output. Of 500
descriptions with one thing wrong the rules refused 99, 226 still gave the right
output, and `agentic` notices the other 175 on any input. The solver's
synthesized copies of all four training pairs validate.
