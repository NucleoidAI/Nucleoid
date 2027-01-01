# Dataset cce03e0d

[Dataset](../../dataset/dataset.cce03e0d.json),
[progress record](../ARC-NUC-cce03e0d.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.cce03e0d.json` annotates the three original training pairs from
`data\training\cce03e0d.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.cce03e0d.json`, eight instances in total, two
per pair. Every input retains its original canvas, 3 by 3, and every output its
own, 9 by 9, cell for cell. Each output is a board with one tile for every cell
of its input. The tile of each cell in color 2 shows the whole picture, and the
others stay empty.

The whole picture as one object falls short, because its box and volume do not
say where the cells of color 2 lie. A list of their places would, but nothing
measures such a list, and no rule would name the color. So each object is a
group, all cells of one color, one to four in these pairs. The color decides
its kind:

```nuc
$Object.kind is l2163 if $Object.color is 2 else l1548
```

`l2163` is the marker, whose cells name the tiles, and `l1548` any other group.
The class, the kinds and the validation rule are those of
[`dataset.c3e719e8.json`](c3e719e8.md), where the marker becomes the whole
board. Here every group, the marker included, is repeated in the marker's tiles:

```nuc
$Object.x is $Object.x@first + canvas_width * (the marker in Object: marker.kind is l2163).x@first
$Object.width is $Object.width@first + canvas_width * ((the marker in Object: marker.kind is l2163).width@first - 1)
```

`y` and `height` follow in the same way, and `volume` is the group's own times
the marker's. Each copy keeps its distance from the edges of its tile, so a
picture with a blank edge fits too, though no pair shows one.

The rules create only `kind`. A group that stands once keeps its orientation,
135 for the diagonal of the first pair. Several copies form no line, corner or
chevron in these pairs, so the last rule gives 0 to the repeated corner and
chevron:

```nuc
$Object.orientation is $Object.orientation@first if $Object.volume is $Object.volume@first else 0
```

Lines that cross a whole tile could join into a longer one, but no pair shows
that. `output_canvas` is `EXACT`. The rules were fixed from the training pairs
before the test pair was read, except the last one: it was added afterwards,
for the second and third training pairs, and changes nothing in the test pair.

The validation rule asks for one object per color. An object that holds cells of
both colors and states no color passes the solver's measuring, and its 2s would
get no tile. The message is the dataset's only quote.
