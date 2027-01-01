import { type Drawing, reactComponent } from "@rbxts/luau-svg";
import React from "@rbxts/react";

const Svg = reactComponent(React);

export const mistakes = (flag: Drawing<"cloth">) => [
	// @ts-expect-error
	<Svg drawing={flag} colors={{ clot: new Color3() }} />,
	// @ts-expect-error
	<Svg drawing={flag} ImageColor3={new Color3()} />,
	// @ts-expect-error
	<Svg size={24} />,
];
