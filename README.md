# luau-svg

Use SVG icons in Roblox, sharp at any size, without uploading images.

![Icons drawn by luau-svg: as they are, with a line round them, in other colours, as panels, and made in code](docs/example.png)

Keep `.svg` files next to your code. A command-line tool turns them into Luau modules, and the game draws them. It works with Luau and roblox-ts, and with React, Vide or plain instances.

## Install

Add the tool with [Rokit](https://github.com/rojo-rbx/rokit), or [download it](https://github.com/LDGerrits/luau-svg/releases):

```sh
rokit add LDGerrits/luau-svg
```

Then add the runtime, which draws the icons in your game:

- **Luau:** copy [`runtime/src`](runtime/src) into your game as `src/shared/svg`.
- **roblox-ts:** `pnpm add "github:LDGerrits/luau-svg#v0.1.0&path:/runtime"`

It isn't on Wally or npm yet.

## Use

```sh
luau-svg init               # set up your project
luau-svg add lucide:heart   # fetch an icon, or add your own .svg files
luau-svg --watch            # turn them into a module, and again when they change
```

In a client script:

```luau
local icons = require(ReplicatedStorage.Shared.icons)
local svg = require(ReplicatedStorage.Shared.svg)

svg.show(imageLabel, icons.heart, { color = Color3.fromHex("E5484D") })
```

Or in React with roblox-ts:

```tsx
import { reactComponent } from "@rbxts/luau-svg";
import React from "@rbxts/react";
import icons from "shared/icons";

const Svg = reactComponent(React);

<Svg drawing={icons.heart} size={24} color={red} />
```

Before you publish, turn on **Enable Mesh / Image APIs** in your game's settings on the Creator Dashboard. Without it, icons only show in Studio.

## What you can do

- Change an icon's colours and line width, or put an outline round it.
- Stretch one small `.svg` into buttons and panels of any size.
- Draw progress rings and charts in code.
- Fetch icons from nearly 300 sets, such as Lucide, Tabler and Phosphor.

The [guide](docs/guide.md) shows how, and lists every setting.

## What it supports

Shapes, strokes, gradients, masks, text, blurs, shadows and CSS styles, so files from Figma and most icon sets work as they are. It doesn't support blend modes, patterns, embedded images or animation. If it can't draw something in a file, it tells you and stops.

## License

MIT
