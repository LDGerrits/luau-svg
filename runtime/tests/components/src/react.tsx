import { type Drawing, reactComponent } from "@rbxts/luau-svg";
import React from "@rbxts/react";

const Svg = reactComponent(React);

export function picture(flag: Drawing<"cloth">) {
	return (
		<Svg
			key="Picture"
			drawing={flag}
			size={24}
			colors={{ cloth: new Color3(0, 0, 1) }}
			Event={{ MouseEnter: () => {} }}
			ZIndex={2}
		>
			<uicorner />
		</Svg>
	);
}
