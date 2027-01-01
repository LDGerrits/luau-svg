/** @jsx Vide.jsx */
import { type Drawing, videComponent } from "@rbxts/luau-svg";
import Vide from "@rbxts/vide";

const Svg = videComponent(Vide);

export function picture(flag: Drawing<"cloth">, blue: () => Color3) {
	return (
		<Svg
			Name="Picture"
			drawing={flag}
			size={() => 24}
			colors={() => ({ cloth: blue() })}
			MouseEnter={() => {}}
			NameChanged={() => {}}
			ZIndex={() => 2}
		>
			<uicorner />
		</Svg>
	);
}
