# luau-svg

Use SVG files in Roblox. They're sharp at any size, and you never upload an image.

![Icons drawn by luau-svg: as they are, with a line round them, in other colours, as panels, and made in code](docs/example.png)

Keep your icons as `.svg` files next to your code. A small command-line tool turns them into Luau modules, and the game draws each icon at the size you show it. To change an icon, edit its file.

It works with Luau and roblox-ts, and with React, Vide or plain instances.

## Install

Get the tool with [mise](https://mise.jdx.dev), or download it from the [releases](https://github.com/LDGerrits/luau-svg/releases):

```sh
mise use github:LDGerrits/luau-svg
```

Then add the runtime, the part that draws in your game. It isn't on Wally or npm yet.

- **Luau:** copy `runtime/src` into your game as `src/shared/svg`.
- **roblox-ts with pnpm:** `pnpm add "github:LDGerrits/luau-svg#v0.1.0&path:/runtime"`
- **roblox-ts with npm:** download this repo, put `install-links=true` in your `.npmrc` and run `npm install <this repo>/runtime`.

On a Mac, a tool that you downloaded with a browser won't start until you run `xattr -d com.apple.quarantine luau-svg`.

## Your first icon

```sh
luau-svg init               # writes luau-svg.toml
luau-svg add lucide:heart   # fetches an icon, or add your own .svg files
luau-svg                    # writes the module; --watch keeps it up to date
```

Show it from a client script:

```luau
local icons = require(ReplicatedStorage.Shared.icons)
local svg = require(ReplicatedStorage.Shared.svg)

local label = Instance.new("ImageLabel")
label.BackgroundTransparency = 1
label.Size = UDim2.fromOffset(48, 48)
label.Parent = screenGui

svg.show(label, icons.heart, { color = Color3.fromHex("E5484D") })
```

In roblox-ts, the imports are `import icons from "shared/icons"` and `import { show } from "@rbxts/luau-svg"`.

Before you publish, turn on **Enable Mesh / Image APIs** in the game's settings on the Creator Dashboard. Without it, icons only show in Studio.

## Showing icons

`svg.show(label, drawing, look?, size?)` fills an ImageLabel or ImageButton, and redraws when the label grows. It returns an object with `set(drawing, look?, size?)` and `destroy()`. When you destroy the label, it cleans up by itself.

Pass a `size` in pixels if you know it. It's faster, and a label that you scale or tween is then drawn only once.

Call `show` again on a label that you `:Clone()`, because the picture doesn't come along.

### Looks

```luau
svg.show(label, icons.flag, {
	color = Color3.new(1, 1, 1), -- replaces `currentColor`
	colors = { cloth = Color3.fromHex("3B82F6") }, -- recolours the shapes with this id
	strokeWidth = 1.5, -- of every line
	outline = { color = Color3.new(), width = 1 }, -- round the whole icon
})
```

Most icons that you fetch are drawn in `currentColor`, which is white until you give a `color`. If `color` does nothing, the file has a fixed colour, often black. [`current_color`](#configuration) fixes that.

### React and Vide

Make the component once:

```tsx
import { reactComponent } from "@rbxts/luau-svg";
import React from "@rbxts/react";

export const Svg = reactComponent(React);
```

Then use it anywhere:

```tsx
<Svg drawing={icons.heart} size={24} color={red} Position={UDim2.fromScale(0.5, 0.5)} />
```

It takes a `drawing`, a `size` and everything in a look. Other props go to the ImageLabel, but `ref` isn't supported. `videComponent(Vide)` does the same for Vide, and there each prop can be a source. Both work from Luau too:

```luau
local Svg = svg.reactComponent(React)
React.createElement(Svg, { drawing = icons.heart, size = 24, color = red })
```

If you make a drawing in code, keep it in a `useMemo` or a `derive`. A new table is a new picture.

### Panels

With a `slice`, one small `.svg` can be every button and panel in your game. The corners keep their shape and the middle stretches, like `SliceCenter` on an image:

```luau
-- A 24 by 24 panel with corners of 8.
svg.show(label, icons.panel, { slice = Rect.new(8, 8, 16, 16) })
```

Each unit is one pixel. For larger corners, pass a `size` for the whole drawing. Here, `48` makes them 16 pixels.

### Preparing icons

An icon that's shown for the first time can take a few frames to appear. To have it ready, draw it while the game loads, with the same size and look that you'll show it with:

```luau
svg.prepareAsync(icons, 24) -- a whole module
svg.prepareAsync({ icons.heart, icons.star }, 24) -- or a few
```

It waits until they're drawn, for ten seconds at most.

## Drawing in code

A drawing is a plain table, so you can build one while the game runs. That's useful for progress rings, charts and badges:

```luau
local function ring(progress: number): svg.Drawing
	return {
		width = 24,
		height = 24,
		shapes = {
			{ d = svg.paths.arc(12, 12, 9, 0, progress * 360), stroke = "currentColor", strokeWidth = 3, strokeLinecap = "round" },
		},
	}
end

local shown = svg.show(label, ring(0))
shown:set(ring(0.4))
```

The fields have the names that SVG uses, written as in React, such as `strokeLinecap` and `fillRule`. If you misspell one, the error tells you the right name. `svg.paths` has `circle`, `rect`, `arc` and `pie`, and [`types.luau`](runtime/src/types.luau) lists every field.

To draw on something other than a label, `svg.pixels(drawing, size, look?)` returns a buffer for an EditableImage of your own.

## What it supports

| | |
| --- | --- |
| Shapes | All of them, with every path command, `use` and `symbol` |
| Fills | Colours, linear and radial gradients, both fill rules |
| Strokes | Width, caps, joins, dashes, gradients |
| Groups | Opacity, clips and masks, also nested |
| Filters | Blurs, shadows, glows and colour changes, from Figma, Sketch, Inkscape or CSS |
| Styles | Attributes, `style` and `<style>` |
| Text | Drawn as paths, with the fonts that you list |
| Not supported | Other filters, blend modes, patterns, images, animation |

If a file uses something that isn't supported, the tool stops and names the file. It never skips a part silently.

We compared 78,600 icons from ten public sets, including Lucide, Tabler, Phosphor and Twemoji, with the pictures that [resvg](https://github.com/linebender/resvg) makes. At 64 pixels, 30 of them differ, each in a tiny detail.

## Fetching icons

`luau-svg add lucide:heart lucide:star` downloads icons from the sets on [Iconify](https://icon-sets.iconify.design), nearly 300 of them. Each becomes an `.svg` in your project, with its author and licence on the first line. The tool warns you when a licence asks for more, such as credit in your game.

If you have several icon folders, choose one with `--to assets/icons`.

## Configuration

`luau-svg init` writes a `luau-svg.toml` like this:

```toml
language = "luau" # or "roblox-ts", which adds types

[[drawings]]
input = "assets/icons/*.svg"
output = "src/shared/icons.luau"
```

You can also set:

- **One module per folder.** `{dir}` is the folder of the `.svg`. With `input = "src/**/icons/*.svg"` and `output = "{dir}/../icons.luau"`, each feature keeps its own icons.
- **Names.** `swim-left.svg` becomes `icons.swimLeft`. Put `names = "pascal"`, `"snake"` or `"file"` at the top for another style.
- **Fonts.** For `<text>`, list the font files at the top: `fonts = ["assets/fonts/*.ttf"]`.
- **A colour to replace.** `current_color = "#000"` in a `[[drawings]]` turns that colour into `currentColor`, so that you can set it in the game.

On CI, `luau-svg --check` fails if a module is out of date. If `--watch` misses changes on a network drive, add `--poll`.

## Performance

A 48-pixel icon takes 0.3 to 1.2 milliseconds to draw on a fast computer, once. An outline makes that two to four times as long, and a shadow or a blur adds about two milliseconds.

Drawing never takes more than 4 milliseconds of a frame. The rest goes to Actors or waits for the next frame. In Studio on a Mac, 120 new icons with an outline appeared within a fifth of a second, without freezing the game.

You can show as many icons as you like. A moment after an icon appears, it stops counting towards Roblox's limit on editable images. The same icon at the same size is stored once. Pictures are at most 1024 pixels long, which is sharp up to 512 on screen.

If you create hundreds of labels at once, give each a `size`, or Roblox recalculates the layout for every one.

Change these before you show anything:

| `svg.settings` | Default | |
| --- | --- | --- |
| `budget` | `4` | Milliseconds of each frame for drawing. `math.huge` draws everything at once |
| `workers` | `4` | Actors that help with drawing. `0` turns them off |
| `density` | `2` | Pixels drawn for each pixel of the layout, for sharp phone screens. `1` uses a quarter of the memory |

## Contributing

Install [mise](https://mise.jdx.dev) and [Rust](https://rustup.rs), then run `mise run check`. [CONTRIBUTING.md](CONTRIBUTING.md) explains the folders, and [docs/internals](docs/internals) the design decisions.

## License

MIT
