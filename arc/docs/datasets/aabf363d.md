# Dataset aabf363d

[Dataset](../../dataset/dataset.aabf363d.json),
[progress record](../ARC-NUC-aabf363d.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.aabf363d.json` annotates the two original training pairs from
`data\training\aabf363d.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.aabf363d.json`, six instances in total, a
figure and a point per pair. Every input and output retains its original 7 by 7
canvas, colors, positions, and zero cells. The inputs show a figure of 12, 12,
and 15 cells in colors 2, 3, and 8, and a lone cell in the bottom left corner,
in colors 4, 6, and 2. Each output is the figure alone, in its place but in the
lone cell's color.

The whole grid as one object would fall short, because one part of it goes and
the other stays, and nothing finer than these two is needed. Class, masks, and
snapshots are made as in `dataset.f76d97a5.json`, and the figure takes its color
with that dataset's statement,
`$Object.color is (the point in Object: point.kind is l7544).color`. The `else`
of the same `if` leaves the point no cell, so its output mask is empty. The
rules create only `kind`, `output_canvas` is `EXACT`, and orientation is 0 in
both states.

Two training pairs leave much open: of 48,048 readings that were tried, 228 give
both outputs. All keep the figure in its place and take the lone cell away, but
the new color could also be twice the number of the old one, 4 for 2 and 6 for
3, and the lone cell could be known by its corner or its higher color number.
The rules read a color as a name, not a number, and know the cell by its size,
which the solver's practice copies keep, while they move it out of its corner.
They do not ask for the smaller object, because they run as each object is
added, and the figure, listed first, would be the smallest until the point
follows. So a marker of two cells would leave both objects without a color.

The validation rule is that of `dataset.f76d97a5.json`, with a point for the
ground: a second point would leave the figure without a color. Its message is
the dataset's only quote. Offline, the rules gave the right output for 184 of
319 divisions of the training grids into objects of one color each, and refused
the other 135, in which a cell of the figure is an object of its own. Of 397
wrong descriptions they refused 14, and 282 still gave the right output.
`agentic` notices 87 of the others by measuring the cells, but not the last 14,
which leave out a color or a volume, give the point a word or a list for its
color, or join the two objects. The rules give the same states in any order.
They were fixed from the training pairs before the test pair was read, and they
annotate it unchanged.
