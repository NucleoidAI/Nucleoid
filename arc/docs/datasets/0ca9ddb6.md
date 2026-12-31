# Dataset 0ca9ddb6

[Dataset](../../dataset/dataset.0ca9ddb6.json),
[progress record](../ARC-NUC-0ca9ddb6.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.0ca9ddb6.json` annotates the three training pairs from
`data\training\0ca9ddb6.json`, followed by its test pair and, at the user's
request, one synthesized use case, with sixteen point instances in total (2, 5,
3, 5, and 1 per pair). Color-1 points gain color-7 orthogonal neighbors; color-2
points gain color-4 diagonal neighbors. Color-6 and color-8 points remain
unchanged. The class takes the optional `kind` first, then `x`, `y`, `width`,
`height`, `orientation`, `volume`, and `vertex_color`. Every point is 1 by 1, so
each implementation passes `width=1, height=1` and `volume=1`. Each point of a
known color takes `kind=l7544`, as in
`kind=l7544, x=2, y=3, width=1, height=1, orientation=0, volume=1, vertex_color=2`,
so no instance takes the default. The declarative rules introduce
`marker_color`, which is absent before the rules run, and, in the same branches
that shift the origin, grow each cross to 3 by 3 with
`$Object.width is $Object.width@first + 2` and
`$Object.height is $Object.height@first + 2`, and count its point and four
markers with `$Object.volume is $Object.volume@first + 4`; color-6 and color-8
points keep their 1 by 1 size and volume 1. The two branches are guarded by
`if $Object.kind is l7544 and $Object.vertex_color is 1:` and
`if $Object.kind is l7544 and $Object.vertex_color is 2:`, with `is`, the
spelling of `==` that [NUC 86](../../../docs/nuc-0086.md) adds: each selects the
points of one color, and its kind test reads the live kind, which never changes,
because no rule assigns `kind`. Their conditions differ in the color, so both
branches stand, while separate `if` rules with the same condition text would
replace each other. An object of any other kind, such as the default `default`
or an invented kind, matches neither branch, whatever its color, so no rule
changes it, and its output state equals its input state. The branches read
colors 1 and 2, and the training pairs show colors 1, 2, 6, and 8, so a point of
any other color is unknown: the use case, the dataset's last pair, holds one
point of color 3, which none of the pairs shows, at the center of an otherwise
zero 9 by 9 canvas, with
`kind=unknown, x=4, y=4, width=1, height=1, orientation=0, volume=1, vertex_color=3`.
It matches neither branch. An unknown object is not drawn, so a third block,
`if $Object.kind is unknown:` with the body `$Object.volume is 0`, leaves it no
cell: its output state keeps its position, its 1 by 1 box, and its color with
`volume` 0, and its output mask and the pair's output are empty. Kinds identify
the geometry: `l7544` is a single point of a training color, and every point
keeps that kind in its output, its cross included. Every instance mask retains
the complete 9 by 9 canvas. Each state's `x` and `y` locate the object on that
canvas. For a cross, the output state gives the shifted pattern origin, derived
from the original point coordinates with `@first` anchors, the pattern's size,
equal to its output mask's bounding box, and its volume, the output mask's
number of nonzero cells. Orientation is 0 in both states because the patterns
are symmetric. The test pair follows the training pairs at the same level, and
the use case follows the test pair, all annotated by the same rules. The guards'
kind and the implementations' kinds are bare words, so the class default
`'default'` is the dataset's only quote. `document()` includes it in the shared
few-shot context for every run by default.
