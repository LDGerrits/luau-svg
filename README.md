# luau-svg

Draws SVG files in Roblox, sharp at any size, without uploading them.

![Icons drawn by luau-svg: as they are, with a line round them, in other colours, as panels, and made in code](docs/example.png)

You keep your icons as `.svg` files beside your code. A small tool turns them into Luau before you build, and the game draws each one the first time it's shown, at the size it's shown. There's nothing to upload, to wait for or to have moderated, and a change is a change to a file.

It works in Luau and in roblox-ts, with plain instances or any UI library.

## Install

**The tool**, with [mise](https://mise.jdx.dev): `mise use github:LDGerrits/luau-svg`. Or take the one for your system from the [releases](https://github.com/LDGerrits/luau-svg/releases).

**The runtime**, which draws in the game. It isn't on Wally or npm yet.

- In Luau, copy `runtime/src` into your game as `src/shared/svg`.
- In roblox-ts with pnpm, run `pnpm add "github:LDGerrits/luau-svg#v0.1.0&path:/runtime"`. With npm, download this repo, put `install-links=true` in an `.npmrc` and run `npm install <this repo>/runtime`. Both give you `@rbxts/luau-svg`.

## Start

1. In the folder of your game, run `luau-svg init`. It writes a `luau-svg.toml`, which says where your `.svg` files are and which module they go in:

   ```toml
   language = "luau" # or "roblox-ts", which gets types as well

   [[drawings]]
   input = "assets/icons/*.svg"
   output = "src/shared/icons.luau"
   ```

2. Put some `.svg` files in that folder, or [fetch a few](#fetch-icons): `luau-svg add lucide:heart lucide:star`.

3. Run `luau-svg`, or leave `luau-svg --watch` on while you work.

4. Show one, in a script on the client:

   ```luau
   local icons = require(ReplicatedStorage.Shared.icons)
   local svg = require(ReplicatedStorage.Shared.svg)

   local label = Instance.new("ImageLabel")
   label.BackgroundTransparency = 1
   label.Size = UDim2.fromOffset(48, 48)
   label.Parent = screenGui
   svg.show(label, icons.heart, { color = Color3.fromHex("E5484D") })
   ```

   In roblox-ts it's `import icons from "shared/icons"` and `import { show } from "@rbxts/luau-svg"`.

5. In the game's settings on the Creator Dashboard, turn on **Enable Mesh / Image APIs**. Roblox asks that of every game that draws its own images. In Studio it works without.

Most icons that you fetch have no colour of their own. They're white until you give one, which doesn't show on a white background.

## Show a drawing

`show(label, drawing, look?, size?)` fills an ImageLabel or ImageButton, and draws it again when that grows. It gives back an object with `set(drawing, look?, size?)` and `destroy()`. Destroying the label is enough to clean up. Another `show` in the same label takes the place of the first, which stays until the new picture is ready.

It works on the client only, as Roblox doesn't send such images on from the server. A `:Clone()` of a label is a new one, so call `show` on that too: the picture that it came with goes away.

A mistake in what you call is an error right there. What goes wrong while it's drawn, such as a mistake in a path, is only told of in the output, and the label keeps what it had.

Give a `size` when you know it: how many pixels long the picture is in the layout. Otherwise a label that grows in, with a `UIScale` or a tween, is drawn several times on the way. It's also faster, as Roblox doesn't have to work out the layout for it.

### In React and Vide

`reactComponent` makes a component with the React of your game. Do that once, in a file of its own:

```tsx
import { reactComponent } from "@rbxts/luau-svg";
import React from "@rbxts/react";

export const Svg = reactComponent(React);
```

```tsx
<Svg drawing={icons.heart} size={24} color={red} Position={UDim2.fromScale(0.5, 0.5)} />
```

`videComponent` does the same for Vide, where each property can be a source: `<Svg drawing={icon} size={24} color={() => color()} />`.

Both work in Luau too:

```luau
local Svg = svg.reactComponent(React)
React.createElement(Svg, { drawing = icons.heart, size = 24, color = red })

local Svg = svg.videComponent(vide)
Svg { drawing = icons.heart, size = 24, color = color }
```

A component takes the `drawing`, its `size` and what a [look](#looks) has, and hands everything else on to its ImageLabel, but for what it sets itself. Without a `size` it's as large as the `.svg` says, unless you give it a `Size`, as a panel with a `slice` needs. The colour is `color`, and not `ImageColor3`, and in React it takes no `ref`. Keep a drawing that's made in code in a `useMemo` or a `derive`, as another table is another picture.

In any other UI library, give `show` the label that the library made.

When a lot is new at once, a label can stay empty for a few frames, and its picture is then there by itself.

`prepareAsync(drawings, size, look?)` draws pictures before they're needed, and waits until they're there. While the game loads, that's `svg.prepareAsync(icons, 24)` for a whole module, or `svg.prepareAsync({ icons.heart, icons.star }, 24)` for some of it. Show each with that `size` and that look. It waits ten seconds at most, and what isn't there by then still comes. Up to 64 MB of what nothing shows is kept, which is some 7,000 icons of 24 pixels.

`pixels(drawing, size, look?)` gives a buffer for an EditableImage of your own, such as on a part.

### Looks

```luau
svg.show(label, icons.flag, {
	color = Color3.new(1, 1, 1), -- what `currentColor` is in the .svg
	colors = { cloth = Color3.fromHex("3B82F6") }, -- for the shapes with this id
	strokeWidth = 1.5, -- of every line
	outline = { color = Color3.new(), width = 1 }, -- round the whole of it
})
```

A drawing that's all `currentColor` is drawn once for every colour, so tweening its `ImageColor3` costs nothing. A `set` without a `color` makes it white again.

When `color` does nothing, the icon has a colour of its own, which is often black. [`current_color`](#more-of-luau-svgtoml) makes that the one you give.

### Panels that stretch

With a `slice`, a drawing fills a label of any shape, and only its middle stretches. So one small `.svg` is every button and panel, with sharp corners. The `slice` is the part that stretches, in the drawing's own units, as `SliceCenter` is of an image:

```luau
-- A panel of 24 by 24 with corners of 8.
svg.show(label, icons.panel, { slice = Rect.new(8, 8, 16, 16) })
```

One unit is one pixel in the layout. For larger corners, give a `size` for the whole drawing: with `48` they're 16 pixels.

## Drawings made in code

A drawing is plain data, so you can make one without a file. That's for what depends on the game: a progress ring, a chart, a badge in a player's colours.

```luau
local function ring(part: number): svg.Drawing
	return {
		width = 24,
		height = 24,
		shapes = {
			{ d = svg.paths.arc(12, 12, 9, 0, part * 360), stroke = "currentColor", strokeWidth = 3, strokeLinecap = "round" },
		},
	}
end

local shown = svg.show(label, ring(0))
shown:set(ring(0.4))
```

The names are those of an SVG, written as in React: `strokeLinecap`, `fillRule`, `stopColor`. They take the same words too, and a wrong one is an error that says what it should be. `paths` has `circle`, `rect`, `arc` and `pie` for what's awkward to write. A group of shapes can have `shadows`, a `spread` and a `blur`. [`types.luau`](runtime/src/types.luau) lists everything there is.

For a picture that's always the same, use a file: you can see it in any drawing program.

## What it draws

| | |
| --- | --- |
| Shapes | Every path command, and `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `use` and `symbol` |
| Fills | Colours, linear and radial gradients with a focus, `spreadMethod` and transforms, in sRGB or linear RGB, both fill rules |
| Lines | Width, caps, joins, miter limit, dashes, gradients |
| Edges | Smooth, or hard with `shape-rendering="crispEdges"` |
| Groups | Opacity, clips and masks, also inside each other |
| Styles | Attributes, `style` and `<style>` |
| Text | As paths, with the fonts that `fonts` in `luau-svg.toml` names |
| Filters | Blurs, spreads, shadows behind and inside, and glows, as Figma, Sketch, Inkscape and `feDropShadow` write them, in sRGB or linear RGB. Changed colours, such as grey or another hue. In CSS: `blur()`, `drop-shadow()`, `grayscale()` and the others, also several in a row |
| Not | Other filters, blend modes, patterns, images, animation |

It stops at what it can't draw, with the name of the file. It never leaves something out quietly. Newer colours such as Figma's `display-p3` and `oklch()` become the nearest that sRGB has. Each change to luau-svg is tested by comparing what the runtime draws with the picture that [resvg](https://github.com/linebender/resvg) makes of the same file. Of the 78,600 icons in ten public sets, such as Lucide, Tabler, Phosphor, Fluent and Twemoji, 30 look different at 64 pixels, each in some very small detail. `mise run test:fidelity <folder>` does this for your own.

## Fetch icons

`luau-svg add lucide:heart lucide:star` puts icons beside your own, from the nearly 300 sets on [icon-sets.iconify.design](https://icon-sets.iconify.design). Each is an `.svg` in your project from then on, with its maker and its licence on the first line, and nothing is fetched when you build. When you have another `heart.svg` already, it becomes `lucide-heart.svg`. Most sets are free to use. When one asks for more than that, such as naming its maker in your game, the tool says so.

With drawings in more than one folder, say which with `--to assets/icons`.

## More of `luau-svg.toml`

- **One module for each folder:** `{dir}` is the folder of the `.svg`. So `input = "src/**/icons/*.svg"` with `output = "{dir}/../icons.luau"` keeps each feature's icons with the feature.
- **Names:** `swim-left.svg` becomes `icons.swimLeft`. With `names = "pascal"` at the top of the file, beside `language`, it's `SwimLeft`. There's also `"snake"` and `"file"`.
- **Fonts:** for `<text>` in an `.svg`, name the files of its fonts at the top as well: `fonts = ["assets/fonts/*.ttf"]`.
- **A colour that the game gives:** many icons are plain black. With `current_color = "#000"` in a `[[drawings]]`, that black becomes `currentColor`, so that `color` changes it.
- **On CI,** `luau-svg --check` fails when a module is out of date, or has lost all its drawings.
- **Your own files are safe:** it only writes over what it wrote itself.
- **Without a config:** `luau-svg assets/icons/*.svg -o src/icons.luau`.

It runs on macOS, Windows, Linux and WSL. On a Mac, a tool that you downloaded with a browser is stopped until you run `xattr -d com.apple.quarantine luau-svg`. On a drive that doesn't tell of changes, such as some network drives, add `--poll` to `--watch`.

## What it costs

**Time.** A 48-pixel icon takes about 0.3 to 1.2 milliseconds to draw on a fast computer, once. With an outline it's two to four times that, a shadow or a blur adds about two milliseconds, and large ones take longer. Drawing takes at most 4 milliseconds of a frame. What doesn't fit goes to a few Actors, which have as much time each, and comes a few frames later. So a screen with 120 new icons with an outline doesn't freeze the game: they're all there within a fifth of a second, while it goes on. A label that showed something keeps that until the new picture is ready. `mise run bench` measures how long drawing takes.

**Size.** A picture is at most 1024 pixels long, as large as Roblox lets one be. That's sharp up to 512 on the screen, and a little softer beyond that.

**How many.** As many as you like. Roblox has little room for images that can change, about 80 MB on a Mac and less on a phone. So luau-svg draws in one of those, and once a picture has been shown for a moment, makes it into content that can't change. That has no such limit, and Roblox keeps it out of memory while nothing shows it. The same icon at about the same size is there once, however often it's shown. In Studio on a Mac, 2,000 different icons of 48 pixels were all there at once, and so were 400 of 200.

**Many at once.** Give each a `size`, or make all the labels first and then show something in each. Roblox works out the whole layout again whenever a size is read after something was added, which for hundreds of labels takes longer than drawing them.

Set these before you show anything:

| `svg.settings` | | |
| --- | --- | --- |
| `budget` | `4` | Milliseconds of a frame that drawing may take. With `math.huge` everything is drawn at once, and the game waits for it |
| `workers` | `4` | How many Actors help. `0` for none |
| `density` | `2` | Pixels drawn for each one that Roblox lays out, for the screens of phones. `1` takes a quarter of the memory |

## Work on it

Install [mise](https://mise.jdx.dev) and [Rust](https://rustup.rs), then `mise run check`. Why things are as they are is in [docs/internals](docs/internals).

## License

MIT
