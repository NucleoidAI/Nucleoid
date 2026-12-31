# Dataset 7fe24cdd

[Dataset](../../dataset/dataset.7fe24cdd.json),
[progress record](../ARC-NUC-7fe24cdd.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.7fe24cdd.json` annotates the three original training pairs from
`data\training\7fe24cdd.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.7fe24cdd.json`, four picture instances in
total, one per pair. Every input retains its original 3 by 3 canvas and every
output its original 6 by 6 canvas, cell for cell. Each input holds one picture
of two or four colors that reaches all four edges of its grid, with 7, 9, and 5
cells in the training pairs and 8 in the test pair. Each output shows the input
grid four times around its bottom-right corner, as in `dataset.46442a0e.json`:
as it is in the top left, and turned by one more quarter turn clockwise in the
top right, the bottom right, and the bottom left. The first two training pairs
each settle this alone, against the 4,095 other ways to turn or mirror the four
copies. Each object is that whole picture, and since it turns as one, no finer
object is needed.

The class, the masks, the snapshots, the kind `l9100`, and the output canvas,
`EXACT`, are as there, and so are the rules, which create `kind` and
`orientations`, with one statement more: `$Object.orientation is 0`. Two
training pictures have empty cells, and such a picture can be a line or a
corner, which points somewhere. The figure of its four copies looks the same
after every quarter turn and points nowhere. `orientation` is 0 in both states
of every pair, but the statement makes the rules right for all 511 outlines that
a 3 by 3 grid can hold, instead of 450. It also keeps a wrong `orientation`,
which the solver does not measure, out of the output state. The pairs leave open
whether a picture turns around the grid's corner or its own; the rules take the
grid's. They were fixed from the training pairs before the test pair was read,
and they annotate it unchanged.

The dataset has no validation rule. On a square grid, as in every pair, its
rules assume nothing that a correctly measured object can break, as for
`dataset.46442a0e.json`; on any other, a figure could start above or left of the
grid, where no canvas grows. Offline, all 929 ways to divide the first and the
third training picture into objects and 500 random ways to divide the second
gave the right output. Of 106 wrong descriptions, 45 still give it and 30 draw
nothing, as for `dataset.62c24649.json`. The other 31 state a wrong volume or
none, which changes no drawing.
