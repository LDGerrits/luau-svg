# Guide

## Looks

```luau
svg.show(label, icons.flag, {
	color = Color3.new(1, 1, 1),
	colors = { cloth = Color3.fromHex("3B82F6") }, -- the shapes with this id
	strokeWidth = 1.5,
	outline = { color = Color3.new(), width = 1 },
})
```

`color` replaces `currentColor` in the file. If the icon has a fixed colour, set [`current_color`](#configuration) first.

`show` returns an object with `set` and `destroy`. Give it a `size` in pixels as the last argument if you scale or tween the label.

## Components

```luau
local Svg = svg.reactComponent(React) -- or svg.videComponent(Vide)
React.createElement(Svg, { drawing = icons.heart, size = 24, color = red })
```

## Panels

A `slice` stretches the middle and leaves the corners alone, like `SliceCenter`:

```luau
svg.show(label, icons.panel, { slice = Rect.new(8, 8, 16, 16) })
```

## Drawing in code

```luau
local function ring(progress: number): svg.Drawing
	return {
		width = 24,
		height = 24,
		shapes = {
			{ d = svg.paths.arc(12, 12, 9, 0, progress * 360), stroke = "currentColor", strokeWidth = 3 },
		},
	}
end

local shown = svg.show(label, ring(0))
shown:set(ring(0.4))
```

The fields are named as in SVG. [`types.luau`](../runtime/src/types.luau) lists them all.

## Loading early

New icons can take a few frames to appear. Draw them while the game loads, at the size you'll show them:

```luau
svg.prepareAsync(icons, 24)
```

## Configuration

`luau-svg init` writes a `luau-svg.toml`. Only `input` and `output` are required:

```toml
language = "luau" # or "roblox-ts"
names = "camel" # or "pascal", "snake" or "file"
fonts = ["assets/fonts/*.ttf"] # for text in an .svg

[[drawings]]
input = "assets/icons/*.svg"
output = "src/shared/icons.luau"
current_color = "#000" # the colour that `color` replaces
```

To give each folder its own module, use `{dir}`: `input = "src/**/icons/*.svg"` with `output = "{dir}/../icons.luau"`.

`luau-svg --check` fails on CI if a module is out of date.
