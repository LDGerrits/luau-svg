# How the runtime draws

## Exact coverage, not samples

Each edge adds to a row what it covers of each pixel, and one walk along the row sums that up. So an edge is as smooth as 256 shades allow, for less work than four samples a pixel. Where two edges of one shape cross within a pixel it's a little off, which nobody sees.

The sum is only right when crossing an edge always leads into the shape or out of it, the same way round. Many files aren't drawn so: two parts that touch go round opposite ways, and a seam shows between them. So the tool turns the parts of a path, and leaves out what lies inside another (`cli/src/turning.rs`). It checks the result all over, and leaves a path alone when its parts cross. In a drawing made in code nobody does that, so have a hole go round the other way than what's around it.

Rejected: doing this in the game, for each picture again. And triangles on a Path2D or in a mesh, as Path2D has no fill and a mesh has no smooth edges.

## Hard edges are the middles of pixels

With hard edges a pixel is in a shape when its middle is, as browsers have it. An edge then adds a whole one to its row or nothing, and the rest stays the same. A line thinner than a pixel would have gaps, so it's drawn a pixel wide and as much fainter.

## Lines are one loop

The outside of a line goes all the way round it, with its corners and ends in it. Rejected: a piece for each stretch and each corner, which is simpler, but where two of them cover the same pixel for a part, it counts twice, and every curve gets bumps.

## An outline is a wider line

It's drawn under the rest, round every loop. What a mask leaves has no path to go round, so its edge is traced from the pixels first. The edge is where a pixel is about a third there: higher, and a very thin line has no outline, lower, and it's further out than the shape. So something fainter than that has none inside a mask. The steps that pixels leave in it are smoothed away, as a wide outline would show them larger. Rejected: working out for each pixel how far it is from the picture. That took several times as long.

## A blur is three averages

Averaging over the neighbours three times differs about one percent from a real blur, and takes as long for a wide one as for a narrow one. A wide blur has nothing sharp in it, so what gets one is drawn several times smaller, and a shadow has a value for several pixels. How many is worked out for each way, as a blur can go far to the sides and not at all down. That made a wide blur twice as fast.

What's blurred reaches past the edge of the picture, as what lies just outside blurs into it. And each group is drawn on a layer no larger than itself, as an emoji has some fifteen that are blurred or cast a shadow.

A spread comes before the blur, in the same few values. So it costs hardly anything in a wide shadow. By less than a whole value it's a mix of both sides, and a picture looks the same at every size.

A blur that goes askew can't be done in rows and columns. So that group is drawn upright, and turned as a picture. That's only for those, as its edges get a little softer.

## Linear RGB is only for the mixing

A layer always holds sRGB, a byte for each colour. What mixes in linear RGB goes there and back for that pixel. Rejected: layers in linear RGB, as dark colours have too few steps there, and show bands.

## What an outline goes round

An outline goes round the shapes, and not round their shadow or blur, which have no edge to go round.

## Each picture is an image of its own

A picture is drawn into an EditableImage, as nothing else can be drawn in. Once it has been shown for a moment it becomes fixed content, with `CreateDataModelContentAsync`, and the EditableImage goes. Fixed content is the same to the byte, and doesn't count towards the little room that Roblox has for EditableImages. It also takes hardly any memory while nothing shows it, where an EditableImage takes its size always, and twice that while it's shown.

- **Only what stays is fixed.** What changes each frame, such as a progress ring, is gone before that. When others wait for room, each is fixed as soon as it's drawn.
- **There's a limit of our own to what can change at once**, well below Roblox's, as the game may want some of it. Who doesn't fit waits for its turn.
- **It's drawn on one pixel first.** A label that's given an image that isn't loaded is empty for a frame, whether that can change or not, unless it stretches it. With `Fit` and `Slice`, Roblox needs the size first. So a new picture that takes the place of another waits a frame, or a label that changes each frame would always be empty. `PreloadAsync` doesn't prevent that, and neither does a label outside the screen or a wholly transparent one, since Roblox doesn't draw those, nor saying the size in `ImageRectSize`. An offline engine doesn't show any of this. One that's fixed already goes in at once, as Roblox still has it a minute after it was last shown.
- **What scrolls onto the screen can be a frame late**, when Roblox had put it out of memory, as with any image.
- **Only `show` can do this**, as labels have to be told of the other content. So nothing hands out the properties for someone else to set, which a picture would have to stay an EditableImage for.

- **What's prepared goes the same way**, as only fixed content is kept while nothing shows it.

Rejected: large pages that pictures share, so that Roblox draws them in one go. It does that only for labels with nothing else between them. With 30 buttons that have an icon and a text, both ways take 94 draw calls. Pages also leave room unused, keep what's gone for as long as one picture on them is shown, and take a good deal of code to share out.

## A frame has room for a little drawing

Drawing stops when it has used its part of a frame, in the middle of a picture if need be, and goes on in the next. Small pictures are mostly done within the frame they're asked in, so that nothing blinks. The rest goes to Actors.

Actors alone aren't enough: Roblox waits for all of them before it shows a frame. With four of them, 120 icons still froze the game for 145 milliseconds, against 355 without. With the same few milliseconds a frame for each, nothing freezes, and it's done in a fifth of the time that it takes without Actors.

A label swaps its picture once the next is loaded, and has one on the way at most. So what changes faster than it can be drawn skips steps, and never stands still.

Where no game runs, such as in a plugin, Actors don't start, and it's all drawn a bit each frame.

## One picture for every colour

What's all `currentColor` is drawn in white, and the label colours it. So a button that changes colour has one picture.

## The components are given their library

Where React or Vide is differs for each game: a Wally package, an npm one, or a copy. So `reactComponent` and `videComponent` take it, and the library needs nothing. The types do name `@rbxts/react` and `@rbxts/vide`, and whoever doesn't have those never sees that.

They stay this thin: `show` does all the work, and each only says when something changed. Another UI library can get one when it's as little.
