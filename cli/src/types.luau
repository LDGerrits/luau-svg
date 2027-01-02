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
