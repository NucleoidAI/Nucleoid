# Dataset bda2d7a6

[Dataset](../../dataset/dataset.bda2d7a6.json),
[progress record](../ARC-NUC-bda2d7a6.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.bda2d7a6.json` annotates the three original training pairs from
`data\training\bda2d7a6.json`, in order, followed by its two test pairs, in the
single canonical `dataset\dataset.bda2d7a6.json`, five picture instances in
total, one per pair. Every input and output retains its original canvas, 6 by 6
in two training pairs and one test pair and 8 by 8 in the other two, cell for
cell. Each input shows square rings one cell wide, one inside the other, around
a center of 2 by 2 cells, in three colors, of which 0 is one in every training
pair. In the output the rings stay in place and their colors trade: in the order
in which they first appear from the edge inward, each color becomes the one
before it, and the first the last.

Of 416 ways to find a ring's new color, 24 give all three training outputs, and
they agree wherever three colors follow each other in the same turn from ring to
ring, as in every pair. The rules trade the colors because rings of one color
then still share one afterwards, as the outermost ring and the center of the
third pair do.

The figure seen first is the whole picture, so it is the one object. One object
for each color falls short, because color 0 trades too and has no cell to
describe. The class adds `ring_colors`, which the
[paragraphs on kinds](../../README.md#kinds) describe. The first object is
`o4d397cda8273 is Object(x=0, y=0, width=6, height=6, orientation=0, volume=32, ring_colors=[3, 2, 0])`.
One `if $Object.kind is l9100:` changes it:

```nuc
$Object.ring_colors is $Object.ring_colors@first.map(color => $Object.ring_colors@first.distinct()[$Object.ring_colors@first.distinct().indexOf(color) - 1])
$Object.width is 2 * $Object.ring_colors.dropWhile(color => color is 0).length
$Object.height is $Object.width
$Object.x is $Object.x@first + ($Object.width@first - $Object.width) / 2
$Object.y is $Object.y@first + ($Object.height@first - $Object.height) / 2
$Object.volume is (those ring in 1..=$Object.ring_colors.length: $Object.ring_colors[-ring] > 0).sum(ring => 8 * ring - 4)
```

Index -1 names the last item, so the first color takes the last one. The state
settles every cell: the first colored ring lies along the edge of the box, each
next one a cell further in, and a ring of color 0 stays empty. The box shrinks
or grows around its own center, so the solver's synthesized copies keep their
place, and those of all three training pairs validate. The rules create `kind`
alone and give the same state in every order. They were fixed from the training
pairs before the test pairs were read, and they annotate them unchanged.
`output_canvas` is `EXACT`.

No pair shows two colors or more than three, a wider ring or a larger center;
listed as rings of equal color, they trade in the same way. The validation rule
refuses a picture that is not alone on its canvas, a list whose colored rings do
not add up to `volume`, as in most pictures that are not square or have an odd
side, and a list that starts further in than the edge of the grid, such as
`[7, 6]` for the second pair. Its message is the dataset's only quote. Offline,
it refused all 524 divisions of the training grids into several objects and 319
of 500 descriptions with one thing wrong. Of the others, 39 still gave the right
output, `agentic` notices 98, and 44 give a ring a wrong color or exchange two
rings, which nothing measures.
