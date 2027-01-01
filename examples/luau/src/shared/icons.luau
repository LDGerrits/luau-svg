--!strict
-- Written by luau-svg from assets/icons/*.svg. Change those, not this.
-- stylua: ignore start

export type Transform = { number }

export type Color = Color3 | "currentColor"

export type Stop = {
	offset: number,
	stopColor: Color,
	stopOpacity: number?,
}

export type Spread = "pad" | "reflect" | "repeat"

export type Interpolation = "sRGB" | "linearRGB"

export type LinearGradient = {
	type: "linear",
	x1: number,
	y1: number,
	x2: number,
	y2: number,
	stops: { Stop },
	spreadMethod: Spread?,
	colorInterpolation: Interpolation?,
	gradientTransform: Transform?,
}

export type RadialGradient = {
	type: "radial",
	cx: number,
	cy: number,
	r: number,
	fx: number?,
	fy: number?,
	fr: number?,
	stops: { Stop },
	spreadMethod: Spread?,
	colorInterpolation: Interpolation?,
	gradientTransform: Transform?,
}

export type Paint = Color | LinearGradient | RadialGradient

export type Shape = {
	d: string,
	fill: Paint?,
	fillRule: ("nonzero" | "evenodd")?,
	stroke: Paint?,
	strokeWidth: number?,
	strokeLinecap: ("butt" | "round" | "square")?,
	strokeLinejoin: ("miter" | "round" | "bevel")?,
	strokeMiterlimit: number?,
	strokeDasharray: { number }?,
	strokeDashoffset: number?,
	opacity: number?,
	shapeRendering: ("auto" | "optimizeSpeed" | "crispEdges" | "geometricPrecision")?,
	transform: Transform?,
	id: string?,
	shapes: nil,
}

export type Size = number | Vector2

export type Shadow = {
	color: Color,
	opacity: number?,
	x: number?,
	y: number?,
	spread: Size?,
	blur: Size?,
	inset: boolean?,
	solid: boolean?,
	knockout: boolean?,
}

export type Group = {
	shapes: { Node },
	shadows: { Shadow }?,
	shadowOnly: boolean?,
	spread: Size?,
	blur: Size?,
	colorInterpolationFilters: Interpolation?,
	opacity: number?,
	mask: { Node }?,
	maskType: ("alpha" | "luminance" | "linearLuminance")?,
	transform: Transform?,
	d: nil,
}

export type Node = Shape | Group

export type Drawing = {
	width: number,
	height: number,
	shapes: { Node },
}

return table.freeze({
	coin = {
		width = 24,
		height = 24,
		shapes = {
			{ d = "M22 12C22 17.523 17.523 22 12 22C6.477 22 2 17.523 2 12C2 6.477 6.477 2 12 2C17.523 2 22 6.477 22 12Z", fill = { type = "radial", cx = 9, cy = 8, r = 16, stops = { { offset = 0, stopColor = Color3.fromHex("FFF3A6") }, { offset = 0.45, stopColor = Color3.fromHex("FFC93C") }, { offset = 1, stopColor = Color3.fromHex("E88A12") } } } },
			{ d = "M19.2 12C19.2 15.976 15.976 19.2 12 19.2C8.024 19.2 4.8 15.976 4.8 12C4.8 8.024 8.024 4.8 12 4.8C15.976 4.8 19.2 8.024 19.2 12Z", stroke = Color3.fromHex("C76B0A"), strokeWidth = 1.2, opacity = 0.55 },
			{ d = "M12 7L13.5 10.2L17 10.7L14.5 13.1L15.1 16.6L12 15L8.9 16.6L9.5 13.1L7 10.7L10.5 10.2Z", fill = Color3.fromHex("C76B0A") },
		},
	} :: Drawing,
	flag = {
		width = 24,
		height = 24,
		shapes = {
			{ d = "M5 3V21", stroke = Color3.fromHex("5B4636"), strokeWidth = 2, strokeLinecap = "round" },
			{ id = "cloth", d = "M6 4C10 2 14 6 19 4V13C14 15 10 11 6 13Z", fill = Color3.fromHex("2F9E6E") },
			{ id = "stripe", d = "M6 7.5C10 5.5 14 9.5 19 7.5V10C14 12 10 8 6 10Z", fill = Color3.fromHex("FFFFFF") },
		},
	} :: Drawing,
	heart = {
		width = 24,
		height = 24,
		shapes = {
			{ d = "M12 21C4 15 2 11.5 2 8.3C2.066 5.886 3.756 3.822 6.11 3.281C8.464 2.739 10.886 3.857 12 6C13.114 3.857 15.536 2.739 17.89 3.281C20.244 3.822 21.934 5.886 22 8.3C22 11.5 20 15 12 21Z", fill = { type = "linear", x1 = 2, y1 = 3.1452, x2 = 2, y2 = 21, stops = { { offset = 0, stopColor = Color3.fromHex("FF8A8A") }, { offset = 1, stopColor = Color3.fromHex("E5173F") } } } },
			{ d = "M5 9C4.883 7.598 5.902 6.357 7.3 6.2", stroke = Color3.fromHex("FFFFFF"), strokeWidth = 1.6, strokeLinecap = "round" },
		},
	} :: Drawing,
	moon = {
		width = 24,
		height = 24,
		shapes = {
			{
				mask = {
					{ d = "M22 12C22 17.523 17.523 22 12 22C6.477 22 2 17.523 2 12C2 6.477 6.477 2 12 2C17.523 2 22 6.477 22 12Z", fill = Color3.fromHex("FFFFFF") },
					{ d = "M25.5 8C25.5 12.694 21.694 16.5 17 16.5C12.306 16.5 8.5 12.694 8.5 8C8.5 3.306 12.306-0.5 17-0.5C21.694-0.5 25.5 3.306 25.5 8Z", fill = Color3.fromHex("000000") },
				},
				maskType = "luminance",
				shapes = {
					{ d = "M0 0H24V24H0Z", fill = { type = "linear", x1 = 0, y1 = 0, x2 = 24, y2 = 24, stops = { { offset = 0, stopColor = Color3.fromHex("B9A6FF") }, { offset = 1, stopColor = Color3.fromHex("5A3FD6") } } } },
				},
			},
		},
	} :: Drawing,
	panel = {
		width = 32,
		height = 32,
		shapes = {
			{ d = "M10 0H22C27.523 0 32 4.477 32 10V22C32 27.523 27.523 32 22 32H10C4.477 32 0 27.523 0 22V10C0 4.477 4.477 0 10 0Z", fill = "currentColor" },
			{ d = "M10 3H22C25.866 3 29 6.134 29 10V19C29 22.866 25.866 26 22 26H10C6.134 26 3 22.866 3 19V10C3 6.134 6.134 3 10 3Z", fill = Color3.fromHex("FFFFFF") },
		},
	} :: Drawing,
	search = {
		width = 24,
		height = 24,
		shapes = {
			{ d = "M17 10.5C17 14.09 14.09 17 10.5 17C6.91 17 4 14.09 4 10.5C4 6.91 6.91 4 10.5 4C14.09 4 17 6.91 17 10.5Z", stroke = "currentColor", strokeWidth = 2.5, strokeLinecap = "round" },
			{ d = "M15.5 15.5L20.5 20.5", stroke = "currentColor", strokeWidth = 2.5, strokeLinecap = "round" },
		},
	} :: Drawing,
	settings = {
		width = 24,
		height = 24,
		shapes = {
			{ d = "M4 7H11M19 7H20M4 17H5M13 17H20", stroke = "currentColor", strokeWidth = 2.5, strokeLinecap = "round" },
			{ d = "M17.5 7C17.5 8.381 16.381 9.5 15 9.5C13.619 9.5 12.5 8.381 12.5 7C12.5 5.619 13.619 4.5 15 4.5C16.381 4.5 17.5 5.619 17.5 7Z", stroke = "currentColor", strokeWidth = 2.5, strokeLinecap = "round" },
			{ d = "M11.5 17C11.5 18.381 10.381 19.5 9 19.5C7.619 19.5 6.5 18.381 6.5 17C6.5 15.619 7.619 14.5 9 14.5C10.381 14.5 11.5 15.619 11.5 17Z", stroke = "currentColor", strokeWidth = 2.5, strokeLinecap = "round" },
		},
	} :: Drawing,
})
