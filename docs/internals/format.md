# The format between the two halves

`runtime/src/types.luau` is what the tool writes and the runtime draws, and what someone writes by hand for a drawing made in code. Its comments say what each field means. This page is why it is as it is.

## Familiar names

Fields are called what an SVG calls them, written as React does (`d`, `strokeLinecap`, `stopColor`), and take the same words. Whoever makes a drawing in code knows those, or finds them anywhere. Rejected: shorter ones, such as `cap`, as each has to be learned. A name that isn't there is an error, which says what it's called.

Only what an SVG has no attribute for has a name of its own. Shadows are called what CSS calls them, and `slice` is as the `SliceCenter` of an image.

Defaults are an SVG's too, but for a missing `fill`: that is none, as a black that nobody asked for is a surprise in code.

## Lines stay lines

The runtime strokes a path itself. So the width of a line can change in the game, an outline can go round any drawing, and the output stays about as small as the `.svg`. Rejected: turning lines, clips and masks into filled areas before the game is built, with a library that works out where shapes overlap. Each of those libraries gets some shapes wrong, and needs a picture of the result to find out which.

## One way to hide

A clip is a mask of opaque shapes, so there is only `mask`. A group with both a clip and a mask is a group in a group.

## Shadows, a spread and a blur, not filters

An SVG has no shadow, only some twenty steps to put a filter together from, and each design tool has its own way to a shadow. But nearly every filter in a file is there for a blur or for shadows. So the tool works out which (`cli/src/effects.rs`), and a group has just those, and a `spread` for what a `<feMorphology>` makes thicker or thinner. That's short, someone can write it by hand, and the runtime can take care of each as a whole.

Rejected: a field for each step. The runtime would have to keep a picture for each, and nobody could write that.

A filter that changes colours, such as `grayscale()`, leaves nothing for the runtime: the tool changes each colour in the file, and gives a gradient more stops where it needs them (`cli/src/change.rs`). That's the same as changing the picture afterwards, unless colours show through one another and the change isn't even, such as a strong contrast. There the tool stops, and so it does at `currentColor`, which it can't know. Rejected: changing each pixel in the game, which costs time and a field in the format for the same picture.

Filters blend in linear RGB unless they say otherwise, which design tools do. So a group has `colorInterpolationFilters`. That goes for its shadows, its blur and the groups in it, and not for its shapes, as those were mixed before the filter had them. The tool leaves it out where nobody would see it, which is nearly always: with one colour, or with nothing see-through, both ways look the same.

A blur and a spread go straight across and down where the filter is. When the file then turns or stretches that askew, the group has a `transform`, and what's in it keeps its own coordinates. Otherwise the tool works every transform into the shapes, but for a moved copy of them in their own colours.

Figma makes alpha 127 times higher before it casts a shadow, as what's see-through casts a whole one there. That leaves jagged edges, so the tool only asks for it (`solid`) when something is see-through.

## As browsers do it

Where the specification leaves something free, or browsers don't keep to it, a file looks as it does in Chrome. So `shape-rendering` counts for shapes, in a mask too, but not for text or a clip, whose edges are always smooth. A gradient listens to `color-interpolation`, which Firefox leaves out. Where Chrome stands alone, the specification wins: a mask goes by the `color-interpolation` on the `<mask>` itself, and not on each shape in it.

A filter cuts what each step makes to its region before the next goes on with it. The tool does so only where that takes more than a fiftieth of the picture. Many regions are a little too small, and nobody sees the difference, while each cut costs a layer. A shadow that's cut out of its shapes, or falls inside them, has to stay one thing. So there it takes more, up to an eighth, and beyond that the tool refuses it.

One thing is better instead: Chrome rounds how far a `<feMorphology>` goes to whole pixels, so a small icon loses what it has at a larger size. Here it goes as far at every size. So does the shadow of a `drop-shadow()`, which Chrome moves by whole units of the drawing only, and that's a lot in an icon of 24.

A filter function of CSS, such as `blur(2px)`, has no region and is never cut. usvg gives it one all the same, and resvg cuts it there, so `filter-functions.svg` stays within that, and the tests of the tool look at the rest.

## No hidden losses

The tool stops at whatever the runtime can't draw, such as a blend mode, and names the file. It never leaves something out with only a warning.

## Types are in each file

A module that the tool writes carries the types it needs, so it requires nothing and works wherever it is put. Luau compares types by their shape, so the runtime takes them.
