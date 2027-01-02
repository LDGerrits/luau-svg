import { type Drawing, paths, reactComponent } from "@rbxts/luau-svg";
import React, { useEffect, useMemo, useState } from "@rbxts/react";
import { createPortal, createRoot } from "@rbxts/react-roblox";
import { Players, RunService } from "@rbxts/services";
import icons from "shared/icons";

const PAPER = Color3.fromHex("FFF8EC");
const INK = Color3.fromHex("43358F");

const Svg = reactComponent(React);

function Ring() {
	const [turn, setTurn] = useState(0);
	useEffect(() => {
		const beat = RunService.Heartbeat.Connect(() => setTurn(((os.clock() / 4) % 1) * 360));
		return () => beat.Disconnect();
	}, []);
	const ring = useMemo<Drawing>(
		() => ({
			width: 24,
			height: 24,
			shapes: [{ d: paths.arc(12, 12, 9, 0, turn), stroke: INK, strokeWidth: 3, strokeLinecap: "round" }],
		}),
		[turn],
	);
	return <Svg drawing={ring} size={72} />;
}

const BLUE_FLAG = { cloth: Color3.fromHex("3B82F6") };

function App() {
	const [isLarge, setLarge] = useState(false);
	return (
		<frame
			AnchorPoint={new Vector2(0.5, 0.5)}
			AutomaticSize="XY"
			BackgroundColor3={PAPER}
			Position={UDim2.fromScale(0.5, 0.5)}
		>
			<uilistlayout FillDirection="Horizontal" VerticalAlignment="Center" />
			<Svg drawing={icons.search} color={INK} size={72} />
			<Svg drawing={icons.coin} size={72} />
			<Svg drawing={icons.flag} colors={BLUE_FLAG} size={72} />
			<Ring />
			<textbutton
				AutoButtonColor={false}
				BackgroundTransparency={1}
				Event={{ Activated: () => setLarge(!isLarge) }}
				Size={UDim2.fromOffset(144, 144)}
				Text=""
			>
				<Svg drawing={icons.heart} size={isLarge ? 144 : 72} />
			</textbutton>
		</frame>
	);
}

const gui = new Instance("ScreenGui");
gui.ResetOnSpawn = false;
gui.Parent = Players.LocalPlayer.WaitForChild("PlayerGui");
createRoot(new Instance("Folder")).render(createPortal(<App />, gui));
