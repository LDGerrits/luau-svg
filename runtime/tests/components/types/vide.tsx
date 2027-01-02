/** @jsx Vide.jsx */
import { type Drawing, videComponent } from "@rbxts/luau-svg";
import Vide from "@rbxts/vide";

const Svg = videComponent(Vide);

export const mistakes = (flag: Drawing<"cloth">) => [
	// @ts-expect-error
	<Svg drawing={flag} colors={{ clot: new Color3() }} />,
	// @ts-expect-error
	<Svg drawing={flag} ImageColor3={new Color3()} />,
	// @ts-expect-error
	<Svg size={24} />,
];
