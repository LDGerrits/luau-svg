--!strict
--!native
--!optimize 2
-- Draws a drawing into a buffer.
local blur = require("./blur")
local coverage = require("./coverage")
local path = require("./path")
local pixels = require("./pixels")
local stroke = require("./stroke")
local trace = require("./trace")
local types = require("./types")

type Layer = pixels.Layer
type Look = types.Look
type Node = types.Node
type Transform = types.Transform

--- How many pixels a straight line may stay from the curve it stands for.
local TOLERANCE = 0.05
--- From this on, something is stretched as much one way as the other.
local EVEN = 0.999
local WHITE = Color3.new(1, 1, 1)

local function times(one: Transform, other: Transform?): Transform
	if not other then
		return one
	end
	local a, b, c, d, e, f = one[1], one[2], one[3], one[4], one[5], one[6]
	return {
		a * other[1] + c * other[2],
		b * other[1] + d * other[2],
		a * other[3] + c * other[4],
		b * other[3] + d * other[4],
		a * other[5] + c * other[6] + e,
		b * other[5] + d * other[6] + f,
	}
end

--- `faint` is for a line with hard edges that's thinner than a pixel: it's a whole one, and as much fainter. When it's only
--- that thin one way, it can't have hard edges (`isSmooth`).
type Corners = {
	tolerance: number,
	contours: { path.Contour },
	line: { { number } },
	faint: number,
	isSmooth: boolean,
}

--- The pixels that something is on: left, top, right and bottom. It's on none when right isn't past left.
type Area = { number }

local function both(one: Area, other: Area): Area
	return {
		math.max(one[1], other[1]),
		math.max(one[2], other[2]),
		math.min(one[3], other[3]),
		math.min(one[4], other[4]),
	}
end

local function grown(area: Area, by: number): Area
	return { area[1] - by, area[2] - by, area[3] + by, area[4] + by }
end

local function nothing() end

--- How many pixels something goes that's moved this far.
local function along(placed: Transform, x: number, y: number): (number, number)
	return placed[1] * x + placed[3] * y, placed[2] * x + placed[4] * y
end

--- How much a size is across and down.
local function sidesOf(size: types.Size?): (number, number)
	if type(size) == "number" then
		return size, size
	elseif size then
		return size.X, size.Y
	end
	return 0, 0
end

--- How many pixels a blur goes, across and down.
local function blurred(placed: Transform, blurSize: types.Size?): (number, number)
	local a, b, c, d = placed[1], placed[2], placed[3], placed[4]
	local across, down = sidesOf(blurSize)
	across, down = math.max(across, 0), math.max(down, 0)
	return math.sqrt((a * across) ^ 2 + (c * down) ^ 2), math.sqrt((b * across) ^ 2 + (d * down) ^ 2)
end

--- How many pixels a spread goes, across and down.
local function widened(placed: Transform, size: types.Size?): (number, number)
	local across, down = sidesOf(size)
	return math.abs(placed[1]) * across + math.abs(placed[3]) * down,
		math.abs(placed[2]) * across + math.abs(placed[4]) * down
end

--- How far from upright something may be without anyone seeing it.
local UPRIGHT = 1e-3

--- Whether a blur and a spread still go straight across and down.
local function isUpright(placed: Transform, blurSize: types.Size?, size: types.Size?): boolean
	local a, b, c, d = placed[1], placed[2], placed[3], placed[4]
	local across, down = sidesOf(blurSize)
	across, down = math.max(across, 0) ^ 2, math.max(down, 0) ^ 2
	local wide, high = (a * a + b * b) * across, (c * c + d * d) * down
	if math.abs(a * b * across + c * d * down) > UPRIGHT * (wide + high) then
		return false
	end
	local wider, higher = sidesOf(size)
	local most = UPRIGHT * math.max(math.abs(a), math.abs(b), math.abs(c), math.abs(d))
	return wider == 0 and higher == 0
		or math.abs(b) <= most and math.abs(c) <= most
		or math.abs(a) <= most and math.abs(d) <= most
end

local function isCrisp(shape: types.Shape): boolean
	return shape.shapeRendering == "crispEdges" or shape.shapeRendering == "optimizeSpeed"
end

local function colorsOf(all: { Node }, colorOf: (types.Shape?, types.Color) -> Color3): (Color3, boolean)
	local first: Color3? = nil
	local isSole = true
	local function meet(color: Color3)
		first = first or color
		isSole = isSole and color == first
	end
	local function look(nodes: { Node })
		for _, node in nodes do
			local group = node :: types.Group
			if group.shapes then
				for _, shadow in group.shadows or {} do
					meet(colorOf(nil, shadow.color))
				end
				if not group.shadowOnly then
					look(group.shapes)
				end
				continue
			end
			local shape = node :: types.Shape
			for _, paint in { shape.fill, shape.stroke } :: { any } do
				for _, stop in if type(paint) == "table" then paint.stops else { { stopColor = paint } } do
					meet(colorOf(shape, stop.stopColor))
				end
			end
		end
	end
	look(all)
	return first or WHITE, isSole
end

--[=[
	Draws it this many pixels wide and high. A `plain` one comes out white, to be coloured by whoever shows it. `pause` is
	called all the way through, and may wait for the next frame.
]=]
local function draw(
	drawing: types.Drawing,
	look: Look,
	width: number,
	height: number,
	plain: boolean,
	pause: (() -> ())?
): buffer
	local rest = pause or nothing
	local own = if plain then WHITE else look.color or WHITE
	local colors, strokeWidth = look.colors, look.strokeWidth
	local whole = pixels.layer(0, 0, width, height)
	local cover = coverage.create(width, height, rest)
	local corners: { [types.Shape]: Corners } = {}
	local masked: { [string]: Layer } = {}

	local function colorOf(node: types.Shape?, color: types.Color): Color3
		local other = if colors and node and node.id then colors[node.id] else nil
		return other or if typeof(color) == "Color3" then color else own
	end

	--- The loops of a path's line.
	local function loopsOf(
		node: types.Shape,
		contours: { path.Contour },
		tolerance: number,
		wide: number
	): { { number } }
		if wide <= 0 then
			return {}
		end
		local pen: stroke.Pen = {
			width = wide,
			cap = node.strokeLinecap or "butt",
			join = node.strokeLinejoin or "miter",
			miterLimit = node.strokeMiterlimit or 4,
		}
		local loops: { { number } } = {}
		for _, contour in contours do
			local pieces = if node.strokeDasharray
				then stroke.dashed(contour, node.strokeDasharray, node.strokeDashoffset or 0, rest)
				else { contour }
			for _, piece in pieces do
				rest()
				for _, loop in stroke.outline(piece, pen, tolerance, rest) do
					table.insert(loops, loop)
				end
			end
		end
		return loops
	end

	--- Everything within `reach` pixels of some loops, in one colour.
	local function halo(brush: pixels.Brush, loops: { { number } }, evenOdd: boolean, placed: Transform, reach: number)
		local a, b, c, d, e, f = placed[1], placed[2], placed[3], placed[4], placed[5], placed[6]
		local pen: stroke.Pen = { width = reach * 2, cap = "round", join = "round", miterLimit = 1 }
		local around: { { number } } = {}
		for _, loop in loops do
			coverage.add(cover, loop, a, b, c, d, e, f)
			if reach <= 0 then
				continue
			end
			local moved = table.create(#loop, 0)
			for index = 1, #loop, 2 do
				local x, y = loop[index], loop[index + 1]
				moved[index], moved[index + 1] = a * x + c * y + e, b * x + d * y + f
			end
			for _, ring in stroke.outline({ points = moved, smooth = {}, closed = true }, pen, TOLERANCE, rest) do
				table.insert(around, ring)
			end
		end
		coverage.sweep(cover, evenOdd, brush)
		for _, ring in around do
			coverage.add(cover, ring, 1, 0, 0, 1, 0, 0)
		end
		coverage.sweep(cover, false, brush)
	end

	local outline = if look.outline and look.outline.width > 0 then look.outline else nil
	local room = if outline then outline.width else 0
	local scaleX, scaleY = width / (drawing.width + 2 * room), height / (drawing.height + 2 * room)
	local reach = room * math.min(scaleX, scaleY)

	local result = whole.pixels
	local unseen, isSole = WHITE, true
	if outline then
		unseen = outline.color
	elseif not plain then
		unseen, isSole = colorsOf(drawing.shapes, colorOf)
	end
	local marks = if isSole then nil else pixels.marksFor(width, height)

	local function paint(onto: Layer, evenOdd: boolean, brush: pixels.Brush, isSure: boolean)
		if onto == whole and not isSure then
			marks = nil
		end
		local kept = if onto == whole then marks else nil
		if not kept then
			coverage.sweep(cover, evenOdd, brush)
			return
		end
		coverage.sweep(cover, evenOdd, function(first, count, much)
			brush(first, count, much)
			pixels.mark(kept, first, count)
		end)
	end

	--- `scale` is the furthest that it stretches anything, and `least` the least far.
	local function cornersOf(node: types.Shape, scale: number, least: number): Corners
		local tolerance = TOLERANCE / scale
		local known = corners[node]
		if known and known.tolerance == tolerance then
			return known
		end
		rest()
		local contours = path.read(node.d, tolerance, rest)
		local wide, faint, isSmooth = strokeWidth or node.strokeWidth or 1, 1, not isCrisp(node)
		if isCrisp(node) and wide * least < 1 then
			if least > EVEN * scale then
				faint = math.max(wide * scale, 0)
				wide = 1 / scale
			else
				isSmooth = true
			end
		end
		local new = {
			tolerance = tolerance,
			contours = contours,
			line = if node.stroke then loopsOf(node, contours, tolerance, wide) else {},
			faint = faint,
			isSmooth = isSmooth,
		}
		corners[node] = new
		return new
	end

	--- Where a shape comes and the corners it has there, unless nothing of it shows.
	local function find(node: types.Shape, placed: Transform): (Transform, Corners?)
		local transform = times(placed, node.transform)
		if (node.opacity or 1) <= 0 then
			return transform, nil
		end
		local a, b, c, d = transform[1], transform[2], transform[3], transform[4]
		-- The furthest it stretches anything.
		local sum, difference = a * a + b * b + c * c + d * d, a * d - b * c
		local scale = math.sqrt((sum + math.sqrt(math.max(0, sum * sum - 4 * difference * difference))) / 2)
		return transform, if scale > 0 then cornersOf(node, scale, math.abs(difference) / scale) else nil
	end

	local function shape(onto: Layer, node: types.Shape, placed: Transform, isOutline: boolean)
		local transform, found = find(node, placed)
		if not found then
			return
		end
		transform = times({ 1, 0, 0, 1, -onto.left, -onto.top }, transform)
		local a, b, c, d, e, f = transform[1], transform[2], transform[3], transform[4], transform[5], transform[6]
		local contours, opacity = found.contours, node.opacity or 1
		local fill, line = node.fill, node.stroke
		if isOutline then
			local brush = pixels.flat(onto.pixels, (outline :: types.Outline).color, 1)
			if fill then
				local loops = {}
				for index, contour in contours do
					loops[index] = contour.points
				end
				halo(brush, loops, node.fillRule == "evenodd", transform, reach)
			end
			if line then
				halo(brush, found.line, false, transform, reach)
			end
			return
		end
		local function ownColorOf(color: types.Color): Color3
			return colorOf(node, color)
		end
		if fill then
			for _, contour in contours do
				coverage.add(cover, contour.points, a, b, c, d, e, f, isCrisp(node))
			end
			paint(
				onto,
				node.fillRule == "evenodd",
				pixels.brush(onto.pixels, onto.width, fill, ownColorOf, opacity, transform)
			)
		end
		if line then
			for _, loop in found.line do
				coverage.add(cover, loop, a, b, c, d, e, f, not found.isSmooth)
			end
			opacity *= found.faint
			paint(onto, false, pixels.brush(onto.pixels, onto.width, line, ownColorOf, opacity, transform))
		end
	end

	local isOutlining, isLeftOut = false, false

	type Effects = { shadows: { types.Shadow }, spread: types.Size?, blur: types.Size?, isNone: boolean }
	local NONE: Effects = { shadows = {}, isNone = true }

	--- What's done to a group as a whole. An outline goes round the shapes, as if there is nothing.
	local function effectsOf(group: types.Group): Effects
		local shadows = group.shadows or {}
		local wider, higher = sidesOf(group.spread)
		local across, down = sidesOf(group.blur)
		if #shadows == 0 and wider == 0 and higher == 0 and across <= 0 and down <= 0 then
			return NONE
		elseif isOutlining then
			isLeftOut = true
			return NONE
		end
		return { shadows = shadows, spread = group.spread, blur = group.blur, isNone = false }
	end

	--- How many pixels past its shapes the shadows of a group go, and how many past those its spread and its blur.
	local function marginsOf(group: types.Group, placed: Transform): (number, number)
		local effects = effectsOf(group)
		local function past(spread: types.Size?, blurSize: types.Size?): number
			local wider, higher = widened(placed, spread)
			return blur.farFor(wider, higher, blurred(placed, blurSize))
		end
		local most = 0
		for _, shadow in effects.shadows do
			local x, y = along(placed, shadow.x or 0, shadow.y or 0)
			local moved = math.ceil(math.max(math.abs(x), math.abs(y)))
			most = math.max(most, past(shadow.spread, shadow.blur) + moved)
		end
		return most, past(effects.spread, effects.blur)
	end

	local groupAreaOf: (types.Group, Transform) -> Area
	local nodes: (Layer, { Node }, Transform, boolean, boolean) -> ()

	local function areaOf(all: { Node }, placed: Transform): Area
		local left, top = math.huge, math.huge
		local right, bottom = -left, -top
		local function meet(x: number, y: number)
			left = math.min(left, x)
			top = math.min(top, y)
			right = math.max(right, x)
			bottom = math.max(bottom, y)
		end
		local function go(loop: { number }, a: number, b: number, c: number, d: number, e: number, f: number)
			for index = 1, #loop, 2 do
				local x, y = loop[index], loop[index + 1]
				meet(a * x + c * y + e, b * x + d * y + f)
			end
		end
		for _, node in all do
			local group = node :: types.Group
			if group.shapes then
				local area = groupAreaOf(group, times(placed, group.transform))
				if area[3] > area[1] and area[4] > area[2] then
					meet(area[1], area[2])
					meet(area[3], area[4])
				end
				continue
			end
			local transform, found = find(node :: types.Shape, placed)
			if found then
				local a, b, c, d, e, f = table.unpack(transform)
				if (node :: types.Shape).fill then
					for _, contour in found.contours do
						go(contour.points, a, b, c, d, e, f)
					end
				end
				for _, loop in found.line do
					go(loop, a, b, c, d, e, f)
				end
			end
		end
		return { left, top, right, bottom }
	end

	function groupAreaOf(group: types.Group, placed: Transform): Area
		local area = areaOf(group.shapes, placed)
		local past, further = marginsOf(group, placed)
		local all = grown(area, past + further)
		return if group.mask then both(all, areaOf(group.mask, placed)) else all
	end

	local seenOf: (types.Group, Transform, Layer) -> Layer?

	--- The same for one that's blurred or spread askew: it's drawn upright, and then turned.
	local function turnedOf(group: types.Group, placed: Transform, seen: Layer): Layer
		local a, b, c, d = placed[1], placed[2], placed[3], placed[4]
		local size = a * d - b * c
		local wide, high = math.sqrt(a * a + b * b), math.sqrt(c * c + d * d)
		if math.abs(size) < 1e-12 then
			return seen
		end
		local upright: Transform = { wide, 0, 0, high, 0, 0 }
		local back = times(upright, { d / size, -b / size, -c / size, a / size, 0, 0 })
		back = times(back, { 1, 0, 0, 1, -placed[5], -placed[6] })
		local left, top, right, bottom = math.huge, math.huge, -math.huge, -math.huge
		for corner = 0, 3 do
			local x, y = seen.left + corner % 2 * seen.width, seen.top + corner // 2 * seen.height
			local column, line = back[1] * x + back[3] * y + back[5], back[2] * x + back[4] * y + back[6]
			left = math.min(left, column)
			top = math.min(top, line)
			right = math.max(right, column)
			bottom = math.max(bottom, line)
		end
		left, top = math.floor(left) - 1, math.floor(top) - 1
		local near = {
			pixels = seen.pixels,
			left = left,
			top = top,
			width = math.ceil(right) + 1 - left,
			height = math.ceil(bottom) + 1 - top,
		}
		local drawn = seenOf(group, upright, near)
		if drawn then
			pixels.turn(seen, drawn, back, rest)
		end
		return seen
	end

	--- What a group looks like by itself, as far as it's on this layer.
	function seenOf(group: types.Group, placed: Transform, onto: Layer): Layer?
		local around = { onto.left, onto.top, onto.left + onto.width, onto.top + onto.height }
		local effects = effectsOf(group)
		local shadows, linear = effects.shadows, group.colorInterpolationFilters == "linearRGB"
		local shown = both(groupAreaOf(group, placed), around)
		if shown[3] <= shown[1] or shown[4] <= shown[2] then
			return nil
		end
		local left, top = math.floor(shown[1]), math.floor(shown[2])
		local seen = pixels.layer(left, top, math.ceil(shown[3]) - left, math.ceil(shown[4]) - top)
		local isStraight = isUpright(placed, effects.blur, effects.spread)
		for _, shadow in shadows do
			isStraight = isStraight and isUpright(placed, shadow.blur, shadow.spread)
		end
		if not isStraight then
			return turnedOf(group, placed, seen)
		end
		local outer = cover

		-- A wide blur needs no sharp picture.
		local across, down = blurred(placed, effects.blur)
		local wide, high = blur.blockFor(across), blur.blockFor(down)
		local small = times({ 1 / wide, 0, 0, 1 / high, 0, 0 }, placed)
		local past, further = marginsOf(group, placed)
		local isChanged = further > 0
		--- The part of an area that can be seen on the layer when it goes this far after it.
		local function near(area: Area, far: number): Layer
			local fromX = math.floor(math.max(area[1], seen.left - far) / wide)
			local fromY = math.floor(math.max(area[2], seen.top - far) / high)
			local toX = math.ceil(math.min(area[3], seen.left + seen.width + far) / wide)
			local toY = math.ceil(math.min(area[4], seen.top + seen.height + far) / high)
			return pixels.layer(fromX, fromY, math.max(0, toX - fromX), math.max(0, toY - fromY))
		end
		local area = areaOf(group.shapes, placed)
		local drawn = if effects.isNone then seen else near(area, past + further)
		cover = coverage.create(drawn.width, drawn.height, rest)
		nodes(drawn, group.shapes, small, false, linear)

		if #shadows > 0 then
			local picture = if isChanged then near(grown(area, past), further) else seen
			local function cast(isInner: boolean)
				for _, shadow in shadows do
					if (shadow.inset or false) ~= isInner then
						continue
					end
					local softAcross, softDown = blurred(small, shadow.blur)
					local wider, higher = widened(small, shadow.spread)
					local x, y = along(small, shadow.x or 0, shadow.y or 0)
					blur.cast(picture, drawn, {
						color = pixels.packed(colorOf(nil, shadow.color), 0),
						opacity = math.clamp(shadow.opacity or 1, 0, 1),
						x = x,
						y = y,
						wider = wider,
						higher = higher,
						across = softAcross,
						down = softDown,
						inner = isInner,
						solid = shadow.solid or false,
						knockout = shadow.knockout or false,
						linear = linear,
					}, rest)
				end
			end
			cast(false)
			if not group.shadowOnly then
				pixels.lay(picture, drawn, 1, linear, rest)
			end
			cast(true)
			drawn = picture
		end
		if isChanged then
			local wider, higher = widened(small, effects.spread)
			blur.soften(seen, drawn, wide, high, wider, higher, across / wide, down / high, linear, rest)
		end
		if group.mask then
			local mask = pixels.layer(left, top, seen.width, seen.height)
			cover = coverage.create(seen.width, seen.height, rest)
			nodes(mask, group.mask, placed, false, false)
			pixels.hide(seen.pixels, mask.pixels, group.maskType or "alpha", rest)
		end
		cover = outer
		return seen
	end

	--- `linear` is for the groups: each is drawn by itself then, and mixed with the rest in linear RGB.
	function nodes(onto: Layer, all: { Node }, placed: Transform, isOutline: boolean, linear: boolean)
		for _, node in all do
			local group = node :: types.Group
			if not group.shapes then
				shape(onto, node :: types.Shape, placed, isOutline)
				continue
			end
			local transform = times(placed, group.transform)
			local opacity = math.min(group.opacity or 1, 1)
			local effects = effectsOf(group)
			if opacity <= 0 or group.shadowOnly and #effects.shadows == 0 then
				continue
			elseif
				not group.mask
				and (
					isOutline
					or effects.isNone
						and opacity >= 1
						and not linear
						and group.colorInterpolationFilters ~= "linearRGB"
				)
			then
				nodes(onto, group.shapes, transform, isOutline, false)
				continue
			end
			local name = `{group} {table.concat(transform, " ")}`
			if isOutline then
				isLeftOut = false
			end
			local seen = (if onto == whole then masked[name] else nil) or seenOf(group, transform, onto)
			if not seen then
				continue
			end
			if isOutline then
				if not isLeftOut then
					masked[name] = seen
				end
				local brush = pixels.flat(onto.pixels, (outline :: types.Outline).color, 1)
				local moved: Transform = { 1, 0, 0, 1, seen.left, seen.top }
				halo(
					brush,
					trace.trace(seen.pixels, seen.width, seen.height, rest),
					false,
					moved,
					reach - trace.OUTSIDE
				)
				continue
			end
			masked[name] = nil
			pixels.lay(onto, seen, opacity, linear, rest)
			if onto == whole then
				marks = nil
			end
		end
	end

	local placed: Transform = { scaleX, 0, 0, scaleY, room * scaleX, room * scaleY }
	pixels.clear(result, unseen)
	if outline then
		isOutlining = true
		nodes(whole, drawing.shapes, placed, true, false)
		isOutlining = false
	end
	nodes(whole, drawing.shapes, placed, false, false)
	if not isSole then
		pixels.bleed(result, marks or pixels.marksOf(result, width, height, 0x1000000, rest), rest)
	end
	return result
end

local function ownShare(all: { Node }): "none" | "some" | "all"
	local hasOwn, hasOther, changes = false, false, false
	type Role = "shows" | "hides" | "hidesByLight"
	local function meet(color: types.Color, role: Role)
		if color ~= "currentColor" then
			hasOther = hasOther or role == "shows"
		elseif role == "shows" then
			hasOwn = true
		else
			changes = true
		end
	end
	local function look(nodes: { Node }, role: Role)
		for _, node in nodes do
			local group = node :: types.Group
			if group.shapes then
				look(group.shapes, if group.shadowOnly then "hides" else role)
				if group.mask then
					look(group.mask, if (group.maskType or "alpha") == "alpha" then "hides" else "hidesByLight")
				end
				if role ~= "hides" then
					for _, shadow in group.shadows or {} do
						meet(shadow.color, role)
					end
				end
				continue
			end
			if role == "hides" then
				continue
			end
			for _, paint in { (node :: types.Shape).fill, (node :: types.Shape).stroke } :: { any } do
				for _, stop in if type(paint) == "table" then paint.stops else { { stopColor = paint } } do
					meet(stop.stopColor, role)
				end
			end
		end
	end
	look(all, "shows")
	return if hasOther or changes then (if hasOwn or changes then "some" else "none") else "all"
end

return { draw = draw, ownShare = ownShare }
