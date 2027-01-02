# @rbxts/luau-svg

Use SVG icons in Roblox, sharp at any size, without uploading images.

This package draws them in the game. [`luau-svg`](https://www.npmjs.com/package/luau-svg) turns your `.svg` files into the modules that it draws:

```sh
npm install @rbxts/luau-svg
npm install --save-dev luau-svg

npx luau-svg init
npx luau-svg add lucide:heart
```

```tsx
import { reactComponent } from "@rbxts/luau-svg";
import React from "@rbxts/react";
import icons from "shared/icons";

const Svg = reactComponent(React);

<Svg drawing={icons.heart} size={24} color={red} />
```

There's a component for Vide too, and `show` for plain instances.

Before you publish, turn on **Enable Mesh / Image APIs** in your game's settings on the Creator Dashboard. Without it, icons only show in Studio.

Read more on [GitHub](https://github.com/LDGerrits/luau-svg).
