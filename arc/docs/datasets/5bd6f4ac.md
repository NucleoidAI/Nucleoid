# Dataset 5bd6f4ac

[Dataset](../../dataset/dataset.5bd6f4ac.json),
[progress record](../ARC-NUC-5bd6f4ac.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.5bd6f4ac.json` annotates the four original training pairs from
`data\training\5bd6f4ac.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.5bd6f4ac.json`, fifteen instances in total,
three per pair. Every input retains its original canvas of 9 by 9 and every
output its own of 3 by 3, cell for cell. Each input is strewn with 18 to 43
cells of many colors, and the output is its upper right corner.

The whole grid falls short as an object: every grid has the same box, but the
cells of the corner fill two rows in the third training pair and three in the
others. So the objects are the corner, with 3 to 6 cells, the cells to its left,
and the cells below it. The class and the kinds are those of
[`dataset.d23f8c26.json`](d23f8c26.md), whose page says why the cells that leave
are two objects and not one. One `if` cuts the corner out:

```nuc
if $Object.kind is l9389:
    $Object.x is $Object.x@first - (canvas_width - 3)
else:
    $Object.volume is 0
```

The place decides the kind. `l9389`, the region that stays, lies wholly in the
last three columns and the first three rows, and `l3142`, a side, wholly outside
them. Any other object reaches across the edge of the corner and is `unknown`.
Every grid is 9 by 9, so the pairs leave open whether the corner is three cells
wide or a third of the grid. The rules take three, because a third is not a
whole number on every canvas.

The rules create only `kind`, and orientation is 0 in both states.
`output_canvas` is `FIT`, which also crops the empty first row of the third
training output. The rules were fixed from the training pairs before the test
pair was read, and they annotate it unchanged.

The validation rule
`if $Object.kind is unknown and any region in Object: region.y is 0:` refuses an
object that reaches across the edge of the corner, because no number says which
of its cells would stay. It asks for an object in the first row because the
solver's moved copies leave that row empty, and there a correct corner reaches
into the fourth row. Its message is the dataset's only quote.
