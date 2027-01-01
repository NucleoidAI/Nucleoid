# Dataset f25fbde4

[Dataset](../../dataset/dataset.f25fbde4.json),
[progress record](../ARC-NUC-f25fbde4.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.f25fbde4.json` annotates the three original training pairs from
`data\training\f25fbde4.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.f25fbde4.json`, four figure instances in
total, one per pair. Every input retains its original canvas of 9 by 9 and every
output its own of 6 by 8, 6 by 6, 8 by 6, and 6 by 10, rows by columns, cell for
cell. Each input shows one figure of 4 to 8 cells in color 4. The output is that
figure, cut out to its box and twice as large: every cell has become a block of
two by two cells.

The object is the whole figure, the shape seen first. It holds every cell that
is not empty, because some of them touch only at a corner. The factor is a fixed
2 and not the largest that fits: the second training figure would fit three
times as large. One `if` holds the change:

```nuc
if $Object.kind is l9100:
    $Object.scale is 2
    $Object.x is 0
    $Object.y is 0
    $Object.width is $Object.scale * $Object.width@first
    $Object.height is $Object.scale * $Object.height@first
    $Object.volume is $Object.scale ** 2 * $Object.volume@first
else:
    $Object.volume is 0
```

The scale and the sizes are as in [`dataset.c59eb873.json`](c59eb873.md), whose
page says why a state has to name its scale. There the whole grid grows from its
corner. Here the figure leaves its place for the output's origin, and
`output_canvas` is `FIT`, because the figure's box is the whole output.

The volume beside the box decides the kind: `l9100`, a whole figure, asks only
that its cells fit in its box. That holds for a figure of any form, and fails
when an implementation leaves out a number that the rules enlarge. The rules
create `kind` and `scale`. Orientation is 0 in both states, because every figure
is a pattern. The rules were fixed from the training pairs before the test pair
was read, and they annotate it unchanged.

The validation rule `if $Object.kind is l9100 and Object.length > 1:` asks for a
figure alone on its canvas, because the parts of a divided one would all move to
the output's origin and cover each other. Rules that place each part by the
corner of all parts raise `Circular Dependency`. The message is the dataset's
only quote.
