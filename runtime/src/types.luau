--!strict

--[=[ `a b c d e f`, as in an SVG: `x' = a x + c y + e` and `y' = b x + d y + f`. ]=]
export type Transform = { number }

--[=[ The colour that is given when the drawing is shown. ]=]
export type Color = Color3 | "currentColor"

export type Stop = {
	--- From 0, where the gradient begins, to 1, where it ends.
	offset: number,
	stopColor: Color,
	stopOpacity: number?,
}

export type Spread = "pad" | "reflect" | "repeat"

--[=[ Whether colours are mixed by their numbers, or as light. ]=]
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
	--- Where it begins, which is its middle unless these say otherwise.
	fx: number?,
	fy: number?,
	--- The radius it begins at.
	fr: number?,
	stops: { Stop },
	spreadMethod: Spread?,
	colorInterpolation: Interpolation?,
	gradientTransform: Transform?,
}

export type Paint = Color | LinearGradient | RadialGradient

export type Shape = {
	--- Every command that an SVG's path has, absolute or relative.
	d: string,
	--- Without one the inside stays empty, unlike in an SVG, where it is black.
	fill: Paint?,
	fillRule: ("nonzero" | "evenodd")?,
	stroke: Paint?,
	--- 1 unless it says otherwise, as are the rest of an SVG's defaults.
	strokeWidth: number?,
	strokeLinecap: ("butt" | "round" | "square")?,
	strokeLinejoin: ("miter" | "round" | "bevel")?,
	strokeMiterlimit: number?,
	strokeDasharray: { number }?,
	strokeDashoffset: number?,
	opacity: number?,
	--- With "crispEdges" and "optimizeSpeed" it has hard edges: a pixel is in it or it isn't.
	shapeRendering: ("auto" | "optimizeSpeed" | "crispEdges" | "geometricPrecision")?,
	transform: Transform?,
	--- What `colors` calls it.
	id: string?,
	--- Tells it from a group.
	shapes: nil,
}

--[=[ As much across as down, or something else for each. ]=]
export type Size = number | Vector2

--[=[ A shadow of the shapes in a group, cast by how opaque they are. ]=]
export type Shadow = {
	color: Color,
	opacity: number?,
	--- How far it lies from the shapes.
	x: number?,
	y: number?,
	--- How much further it goes than the shapes on each side, or less far when it's below 0.
	spread: Size?,
	--- How blurred it is: the `stdDeviation` of an SVG, which is half of what a design tool calls a blur.
	blur: Size?,
	--- It falls inside the shapes, over them, and not behind them.
	inset: boolean?,
	--- Shapes that are partly see-through cast the shadow of opaque ones.
	solid: boolean?,
	--- It doesn't show through the shapes.
	knockout: boolean?,
}

--[=[ Shapes that are drawn together first, and then laid over the rest as one. ]=]
export type Group = {
	shapes: { Node },
	--- Those behind the shapes lie over one another in this order, and so do those inside.
	shadows: { Shadow }?,
	--- Only the shadows show, and not the shapes.
	shadowOnly: boolean?,
	--- Makes all of it thicker on each side, the shadows too, or thinner when it's below 0.
	spread: Size?,
	--- Blurs all of it, the shadows too: the `stdDeviation` of an SVG.
	blur: Size?,
	--- How its shadows, its blur and the groups in it are mixed. The shapes in it always mix in sRGB, and so does all of it
	--- without this, where an SVG takes linearRGB.
	colorInterpolationFilters: Interpolation?,
	opacity: number?,
	--- The group shows only where these are.
	mask: { Node }?,
	--- Whether it goes by how opaque the mask is, which is the default, or by how bright as well, in sRGB or in linear RGB.
	maskType: ("alpha" | "luminance" | "linearLuminance")?,
	transform: Transform?,
	d: nil,
}

export type Node = Shape | Group

--[=[ A picture in shapes. What lies outside `0 0 width height` is cut off. ]=]
export type Drawing = {
	width: number,
	height: number,
	shapes: { Node },
}

export type Outline = {
	color: Color3,
	--- How far it goes past the edge, in the drawing's own units.
	width: number,
}

export type Look = {
	--- What `currentColor` is. White unless this says otherwise.
	color: Color3?,
	--- Other colours for the shapes with these ids.
	colors: { [string]: Color3 }?,
	--- Another width for every line, in the drawing's own units.
	strokeWidth: number?,
	--- A line round the whole of it. The picture gets room for it on every side.
	outline: Outline?,
	--- The part that stretches when the label has another shape, in the drawing's own units, as `SliceCenter` is of an image.
	--- What's outside it keeps its shape, such as the corners of a panel. One unit is one pixel in the layout, unless a
	--- `size` is given for the whole drawing.
	slice: Rect?,
}

return nil
