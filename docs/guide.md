# Guide

The examples are in Luau. In roblox-ts everything has the same name, and is imported from `@rbxts/luau-svg`.

## Show an icon

`svg.show(label, drawing, look?, size?)` fills an ImageLabel or ImageButton, and redraws when the label grows. It returns an object with `set(drawing, look?, size?)` and `destroy()`. When you destroy the label, it cleans up by itself.

Pass a `size` in pixels if you know it. It's faster, above all for a label that you scale or tween.

Call `show` again on a label that you `:Clone()`, because the picture doesn't come along.

## Change how it looks

```luau
svg.show(label, icons.flag, {
	color = Color3.new(1, 1, 1), -- replaces `currentColor`
	colors = { cloth = Color3.fromHex("3B82F6") }, -- recolours the shapes with this id
	strokeWidth = 1.5, -- of every line
	outline = { color = Color3.new(), width = 1 }, -- round the whole icon
})
```

If `color` does nothing, the file has a fixed colour, often black. [`current_color`](#configuration) fixes that.

## React and Vide

`svg.reactComponent(React)` and `svg.videComponent(Vide)` each make a component. Do that once, and use it everywhere:

```luau
local Svg = svg.reactComponent(React)
React.createElement(Svg, { drawing = icons.heart, size = 24, color = red })
```

It takes a `drawing`, a `size` and everything in a look. Other props go to the ImageLabel, but `ref` isn't supported. In Vide, each prop can be a source.

If you make a drawing in code, keep it in a `useMemo` or a `derive`. A new table is a new picture.

## Panels

With a `slice`, the corners of a drawing keep their shape and the middle stretches, like `SliceCenter` on an image:

```luau
-- A 24 by 24 panel with corners of 8.
svg.show(label, icons.panel, { slice = Rect.new(8, 8, 16, 16) })
```

For larger corners, pass a `size`. Here, `48` doubles them.

## Draw in code

A drawing is a plain table, so you can build one while the game runs:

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

The fields have the names that SVG uses, written as in React. [`types.luau`](../runtime/src/types.luau) lists them all. `svg.paths` also has `circle`, `rect` and `pie`.

To draw on something other than a label, `svg.pixels(drawing, size, look?)` returns a buffer for an EditableImage of your own.

## Load icons early

A new icon can take a few frames to appear. To avoid that, draw it while the game loads, with the size and look that you'll show it with:

```luau
svg.prepareAsync(icons, 24)
```

## Fetch icons

`luau-svg add lucide:heart lucide:star` downloads icons from [Iconify](https://icon-sets.iconify.design). Each becomes an `.svg` in your project, with its author and licence on the first line.

## Configuration

`luau-svg init` writes a `luau-svg.toml`:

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

On CI, `luau-svg --check` fails if a module is out of date. `luau-svg --help` lists the other options.

## Settings

The defaults suit most games. To change one, do it before you show anything:

| `svg.settings` | Default | |
| --- | --- | --- |
| `budget` | `4` | Milliseconds of each frame for drawing |
| `workers` | `4` | Actors that help with drawing |
| `density` | `2` | Sharpness on phone screens. `1` uses less memory |

## Install without Rokit

- **mise:** `mise use github:LDGerrits/luau-svg`
- **A download:** on a Mac, run `xattr -d com.apple.quarantine luau-svg` if you used a browser.
- **The runtime with npm:** download this repo, put `install-links=true` in your `.npmrc` and run `npm install <this repo>/runtime`.
