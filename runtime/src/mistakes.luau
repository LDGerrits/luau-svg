--!strict
--- What's wrong with what the game gives, in words for whoever wrote it. Nothing when it's right.

local LOOK = { color = "Color3", colors = "table", strokeWidth = "number", outline = "table", slice = "Rect" }

local function called(value: any): string
	local kind = typeof(value)
	return if kind == "string" then `"{value}"` elseif kind == "Instance" then `a {value.ClassName}` else `a {kind}`
end

local function inLook(look: any): string?
	if look == nil then
		return nil
	elseif type(look) ~= "table" then
		return `luau-svg: the look is {called(look)}, and not a table. A size comes after it: show(label, drawing, nil, 24)`
	end
	for name, value in look do
		local kind = (LOOK :: { [any]: string })[name]
		if not kind then
			return `luau-svg: a look has no {name}, only color, colors, strokeWidth, outline and slice`
		elseif typeof(value) ~= kind then
			return `luau-svg: the {name} of a look has to be a {kind}, and not {called(value)}`
		end
	end
	local outline = look.outline
	if outline and (typeof(outline.color) ~= "Color3" or type(outline.width) ~= "number") then
		return "luau-svg: an outline needs a color, which is a Color3, and a width, which is a number"
	end
	for id, color in look.colors or {} do
		if typeof(color) ~= "Color3" then
			return `luau-svg: the color for {id} has to be a Color3, and not {called(color)}`
		end
	end
	return nil
end

local function inSize(size: any): string?
	return if size == nil or type(size) == "number"
		then nil
		else `luau-svg: the size is {called(size)}, and not a number. It's how many pixels long the picture is`
end

local function inLabel(label: any): string?
	local isRight = typeof(label) == "Instance"
		and ((label :: Instance):IsA("ImageLabel") or (label :: Instance):IsA("ImageButton"))
	return if isRight
		then nil
		else `luau-svg: a drawing goes in an ImageLabel or an ImageButton, and not in {called(label)}`
end

local function inColor(color: any): string?
	return if color == "currentColor" or typeof(color) == "Color3"
		then nil
		else `luau-svg: a color in a drawing is a Color3 or "currentColor", and not {called(color)}`
end

local SHAPE = {
	"d",
	"fill",
	"fillRule",
	"stroke",
	"strokeWidth",
	"strokeLinecap",
	"strokeLinejoin",
	"strokeMiterlimit",
	"strokeDasharray",
	"strokeDashoffset",
	"opacity",
	"shapeRendering",
	"transform",
	"id",
}
local GROUP = {
	"shapes",
	"shadows",
	"shadowOnly",
	"spread",
	"blur",
	"colorInterpolationFilters",
	"opacity",
	"mask",
	"maskType",
	"transform",
}
local SHADOW = { "color", "opacity", "x", "y", "spread", "blur", "inset", "solid", "knockout" }
local LINEAR = { "type", "x1", "y1", "x2", "y2", "stops", "spreadMethod", "colorInterpolation", "gradientTransform" }
local RADIAL = {
	"type",
	"cx",
	"cy",
	"r",
	"fx",
	"fy",
	"fr",
	"stops",
	"spreadMethod",
	"colorInterpolation",
	"gradientTransform",
}
local STOP = { "offset", "stopColor", "stopOpacity" }

local WORDS: { [string]: { string } } = {
	fillRule = { "nonzero", "evenodd" },
	strokeLinecap = { "butt", "round", "square" },
	strokeLinejoin = { "miter", "round", "bevel" },
	shapeRendering = { "auto", "optimizeSpeed", "crispEdges", "geometricPrecision" },
	spreadMethod = { "pad", "reflect", "repeat" },
	colorInterpolation = { "sRGB", "linearRGB" },
	colorInterpolationFilters = { "sRGB", "linearRGB" },
	maskType = { "alpha", "luminance", "linearLuminance" },
}

local function listed(names: { string }, last: string): string
	return `{table.concat(names, ", ", 1, #names - 1)} {last} {names[#names]}`
end

--- `stroke-linecap` and `strokeLineCap` are both close to `strokeLinecap`.
local function bare(name: string): string
	return (string.gsub(string.lower(name), "[-_:]", ""))
end

local function inFields(what: string, fields: { string }, thing: any): string?
	for name, value in thing do
		if not table.find(fields, name) then
			for _, field in fields do
				if bare(tostring(name)) == bare(field) then
					return `luau-svg: {what} has no {name}. It's called {field}`
				end
			end
			return `luau-svg: {what} has no {name}, only {listed(fields, "and")}`
		end
		local words = WORDS[name]
		if words and not table.find(words, value) then
			local quoted = {}
			for index, word in words do
				quoted[index] = `"{word}"`
			end
			return `luau-svg: the {name} of {what} is {listed(quoted, "or")}, and not {called(value)}`
		end
	end
	return nil
end

local function inPaint(paint: any): string?
	if type(paint) ~= "table" then
		return if paint == nil then nil else inColor(paint)
	elseif paint.type ~= "linear" and paint.type ~= "radial" then
		return `luau-svg: the type of a gradient is "linear" or "radial", and not {called(paint.type)}`
	elseif type(paint.stops) ~= "table" then
		return "luau-svg: a gradient has no stops"
	end
	local mistake = inFields(`a {paint.type} gradient`, if paint.type == "linear" then LINEAR else RADIAL, paint)
	for _, stop in paint.stops do
		mistake = mistake or inFields("a stop of a gradient", STOP, stop) or inColor(stop.stopColor)
	end
	return mistake
end

local function inShape(shape: any): string?
	return inFields("a shape", SHAPE, shape)
		or inPaint(shape.fill)
		or inPaint(shape.stroke)
		or if type(shape.d) == "string"
			then nil
			else "luau-svg: a shape in a drawing has no d, which is its path, and no shapes as a group has"
end

local function inNodes(nodes: any): string?
	for _, node in nodes do
		local mistake: string?
		if type(node) ~= "table" then
			mistake = `luau-svg: the shapes of a drawing are tables, and not {called(node)}`
		elseif node.shapes then
			mistake = inFields("a group", GROUP, node) or inNodes(node.shapes) or inNodes(node.mask or {})
			for _, shadow in node.shadows or {} do
				mistake = mistake or inFields("a shadow", SHADOW, shadow) or inColor(shadow.color)
			end
		else
			mistake = inShape(node)
		end
		if mistake then
			return mistake
		end
	end
	return nil
end

local function inDrawing(drawing: any): string?
	if drawing == nil then
		return "luau-svg: the drawing is nil. Is that what the icon is called?"
	elseif type(drawing) ~= "table" then
		return `luau-svg: the drawing is {called(drawing)}. Give what the module has, such as icons.heart`
	elseif type(drawing.width) ~= "number" or type(drawing.height) ~= "number" or type(drawing.shapes) ~= "table" then
		return "luau-svg: this table is no drawing, as that has a width, a height and shapes. Give one of a module, such as "
			.. "icons.heart, and not all of them"
	end
	return inNodes(drawing.shapes)
end

return {
	inDrawing = inDrawing,
	inLook = inLook,
	inSize = inSize,
	inLabel = inLabel,
}
