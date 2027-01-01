--!strict
--!native
--!optimize 2
-- Blurs what's drawn, makes it thicker, and casts shadows of it. Averaging with the neighbours three times comes as close to a real blur as
-- an eye can tell, and takes as long for a wide one as for a narrow one.
local pixels = require("./pixels")

type Layer = pixels.Layer

--- Either numbers or vectors. A phone runs this without native code, where a vector costs as much as a single number.
type Values = { any }

--- What's blurred: a value for each block of pixels, `wide` and `high`. `left` and `top` are where the first one is, and
--- outside of them everything is `zero`.
type Plane = {
	values: Values,
	zero: any,
	width: number,
	height: number,
	wide: number,
	high: number,
	left: number,
	top: number,
}

export type Cast = {
	color: number,
	opacity: number,
	x: number,
	y: number,
	--- How much further it goes on each side, in pixels.
	wider: number,
	higher: number,
	--- The standard deviations of its blur, in pixels.
	across: number,
	down: number,
	inner: boolean,
	solid: boolean,
	knockout: boolean,
	linear: boolean,
}

--- A blur this wide, in blocks, is as smooth as with a value for each pixel.
local LEAST = 2
--- What averaging over the blocks and filling in between them blurs by itself.
local ALREADY = 1 / 4
--- How many times more opaque something solid is than it was drawn.
local SOLID = 127

--[=[ How many pixels past something its blur goes. ]=]
local function reach(deviation: number): number
	return if deviation > 0 then math.ceil(3 * deviation) + 3 else 0
end

--[=[ How many pixels long the blocks can be, the way that something is blurred this much. ]=]
local function blockFor(deviation: number): number
	return math.max(1, deviation // LEAST)
end

--- Blurs each of some lines, which are `count` values that lie `step` apart, and moves it by a part of a value.
local function along(
	values: Values,
	zero: any,
	lines: number,
	lineStep: number,
	count: number,
	step: number,
	variance: number,
	between: number,
	rest: () -> ()
)
	if variance <= 0 and between == 0 then
		return
	end
	-- Each time it averages this far to both sides, and a part of the next. Moving it by a part of a value blurs it too.
	local each = math.max(variance - between * (1 - between), 0) / 3
	local far = math.floor((math.sqrt(12 * each + 1) - 1) / 2)
	local part = (2 * far + 1) * (far * (far + 1) - 3 * each) / (6 * (each - (far + 1) ^ 2))
	local whole = 1 / (2 * far + 1 + 2 * part)
	local edge = part * whole
	local pad = far + 1

	local from: Values = table.create(count + 2 * pad, zero)
	local to: Values = table.create(count + 2 * pad, zero)
	for line = 0, lines - 1 do
		rest()
		local at = line * lineStep + 1
		local isEmpty = true
		for index = pad + 1, pad + count do
			local value = values[at]
			if value ~= zero then
				isEmpty = false
			end
			from[index] = value
			at += step
		end
		if isEmpty then
			continue
		end
		if between ~= 0 then
			for index = pad + 1, pad + count do
				to[index] = from[index] * (1 - between) + from[index - 1] * between
			end
			from, to = to, from
		end
		if each > 0 then
			for _ = 1, 3 do
				local sum, last = zero, zero
				for index = pad + 1, math.min(pad + 1 + far, pad + count) do
					sum += from[index]
				end
				for index = pad + 1, pad + count do
					local new, old = from[index + pad], from[index - far]
					to[index] = sum * whole + (last + new) * edge
					sum += new - old
					last = old
				end
				from, to = to, from
			end
		end
		at = line * lineStep + 1
		for index = pad + 1, pad + count do
			values[at] = from[index]
			at += step
		end
	end
end

--- Blurs it, and moves it by a part of a value. All of it is in values and not in pixels.
local function blurPlane(plane: Plane, across: number, down: number, x: number, y: number, rest: () -> ())
	local values, width, height = plane.values, plane.width, plane.height
	local function varianceOf(deviation: number, block: number): number
		return deviation ^ 2 - (if block > 1 then ALREADY else 0)
	end
	along(values, plane.zero, height, width, width, 1, varianceOf(across, plane.wide), x, rest)
	along(values, plane.zero, width, 1, height, width, varianceOf(down, plane.high), y, rest)
end

--- One for what comes onto a layer from another, when that's spread and then blurred this far.
local function planeFor(
	from: Layer,
	onto: Layer,
	wide: number,
	high: number,
	wider: number,
	higher: number,
	across: number,
	down: number,
	zero: any
): Plane
	local function side(start: number, long: number, other: number, otherLong: number, spread: number, past: number)
		spread = math.ceil(math.abs(spread))
		local finish, otherFinish = start + long, other + otherLong
		-- It has what's looked at, and what's blurred on its way.
		local first = math.min(math.max(start, other - spread - past), math.max(start - spread, other) - past)
		local last =
			math.max(math.min(finish, otherFinish + spread + past), math.min(finish + spread, otherFinish) + past)
		return first, math.max(0, last - first)
	end
	local left, long = side(from.left, from.width, onto.left, onto.width, wider, reach(across) + wide)
	local top, tall = side(from.top, from.height, onto.top, onto.height, higher, reach(down) + high)
	local width, height = math.ceil(long / wide), math.ceil(tall / high)
	return {
		values = table.create(width * height, zero),
		zero = zero,
		width = width,
		height = height,
		wide = wide,
		high = high,
		left = left,
		top = top,
	}
end

--- Fills `line` with `count` pixels from `x` and `y` on. `mixed` is room to work in.
local function row(from: Plane, x: number, y: number, count: number, line: Values, mixed: Values)
	local values, width, height, zero = from.values, from.width, from.height, from.zero
	local down = (y - from.top + 0.5) / from.high - 0.5
	local above = math.floor(down)
	local much = down - above
	local top = if above >= 0 and above < height then above * width else nil
	local bottom = if much > 0 and above + 1 >= 0 and above + 1 < height then (above + 1) * width else nil
	for index = 1, width do
		local value = if top then values[top + index] * (1 - much) else zero
		mixed[index] = if bottom then value + values[bottom + index] * much else value
	end
	local wide = from.wide
	local across = (x - from.left + 0.5) / wide - 0.5
	local block = math.floor(across)
	local part = across - block
	local value = mixed[block + 1] or zero
	local more = (mixed[block + 2] or zero) - value
	for index = 1, count do
		line[index] = value + more * part
		part += 1 / wide
		if part >= 1 then
			part -= 1
			block += 1
			value = mixed[block + 1] or zero
			more = (mixed[block + 2] or zero) - value
		end
	end
end

--- The colour of all there is, or nothing when there are several.
local function soleColor(from: Layer, rest: () -> ()): number?
	local sole: number? = nil
	for y = 0, from.height - 1 do
		rest()
		for at = y * from.width * 4, (y + 1) * from.width * 4 - 4, 4 do
			local color = buffer.readu32(from.pixels, at)
			if color >= 0x1000000 then
				color = bit32.band(color, 0xFFFFFF)
				if sole and color ~= sole then
					return nil
				end
				sole = color
			end
		end
	end
	return sole or 0
end

--- Adds how opaque each pixel is, from 0 to 255.
local function addAlphas(into: Plane, from: Layer, solid: boolean, rest: () -> ())
	local values, wide, high, across = into.values, into.wide, into.high, into.width
	local picture, width = from.pixels, from.width
	local share = 1 / (wide * high)
	local first, last = math.max(0, into.left - from.left), math.min(width, into.left + across * wide - from.left) - 1
	for y = math.max(from.top, into.top), math.min(from.top + from.height, into.top + into.height * high) - 1 do
		rest()
		local start = (y - into.top) // high * across + 1
		local at = (y - from.top) * width
		local past = from.left - into.left
		for x = first, last do
			local alpha = buffer.readu8(picture, (at + x) * 4 + 3)
			if alpha > 0 then
				local block = start + (x + past) // wide
				values[block] += (if solid then math.min(alpha * SOLID, 255) else alpha) * share
			end
		end
	end
end

--- Sets what each pixel has of every colour, times how opaque it is.
local function setColors(into: Plane, from: Layer, linear: boolean, rest: () -> ())
	local values, picture, width = into.values, from.pixels, from.width
	local lights = pixels.LIGHTS
	local first, last = math.max(from.left, into.left), math.min(from.left + width, into.left + into.width) - 1
	for y = math.max(from.top, into.top), math.min(from.top + from.height, into.top + into.height) - 1 do
		rest()
		local at = (y - from.top) * width - from.left
		local to = (y - into.top) * into.width - into.left + 1
		for x = first, last do
			local color = buffer.readu32(picture, (at + x) * 4)
			if color < 0x1000000 then
				continue
			end
			local red, green, blue = bit32.band(color, 0xFF), bit32.extract(color, 8, 8), bit32.extract(color, 16, 8)
			if linear then
				red, green, blue = lights[red + 1], lights[green + 1], lights[blue + 1]
			end
			values[to + x] = vector.create(red, green, blue) * bit32.rshift(color, 24)
		end
	end
end

--- Writes a row of pixels from how opaque each is, and what it has of every colour. `sole` is the colour when there's one.
local function write(
	picture: buffer,
	at: number,
	count: number,
	alphas: Values,
	colors: Values?,
	sole: number,
	linear: boolean
)
	local values, fine = pixels.VALUES, pixels.FINE
	for index = 1, count do
		local alpha = alphas[index]
		if alpha >= 0.5 then
			local color = sole
			if colors then
				local parts = colors[index] / alpha
				local red, green, blue = parts.x, parts.y, parts.z
				-- Adding up leaves a little less than nothing, or more than all.
				if linear then
					red = buffer.readu8(values, math.clamp((red * fine + 0.5) // 1, 0, fine))
					green = buffer.readu8(values, math.clamp((green * fine + 0.5) // 1, 0, fine))
					blue = buffer.readu8(values, math.clamp((blue * fine + 0.5) // 1, 0, fine))
				else
					red = math.clamp((red + 0.5) // 1, 0, 255)
					green = math.clamp((green + 0.5) // 1, 0, 255)
					blue = math.clamp((blue + 0.5) // 1, 0, 255)
				end
				color = blue * 0x10000 + green * 0x100 + red
			end
			buffer.writeu32(picture, at, (alpha + 0.5) // 1 * 0x1000000 + color)
		end
		at += 4
	end
end

--- Gives each value of some lines the most there is up to `far` beside it, or the least when that's below 0. What were lines
--- are columns then, and the other way round.
local function widen(values: Values, zero: any, lines: number, count: number, far: number, rest: () -> ()): Values
	local kind: any = if zero == 0 then math else vector
	local pick: (any, any) -> any = if far > 0 then kind.max else kind.min
	local whole = math.min(math.floor(math.abs(far)), count)
	local part = if whole < count then math.abs(far) - whole else 0
	-- In stretches as long as it looks, each value has the most of those before it there, and of those after. Wherever it
	-- looks, it's in two of them.
	local stretch, pad = 2 * whole + 1, whole + 1
	local all = count + 2 * pad
	local line: Values = table.create(all, zero)
	local before: Values, after: Values = table.create(all, zero), table.create(all, zero)
	local new: Values = table.create(lines * count, zero)
	for index = 1, lines do
		rest()
		local isEmpty = true
		local at = (index - 1) * count
		for column = 1, count do
			local value = values[at + column]
			line[pad + column] = value
			isEmpty = isEmpty and value == zero
		end
		if isEmpty then
			continue
		end
		for from = 1, all, stretch do
			local to = math.min(from + stretch - 1, all)
			local most = line[from]
			before[from] = most
			for column = from + 1, to do
				most = pick(most, line[column])
				before[column] = most
			end
			most = line[to]
			after[to] = most
			for column = to - 1, from, -1 do
				most = pick(most, line[column])
				after[column] = most
			end
		end
		at = index
		for from = 2, count + 1 do
			local to = from + 2 * whole
			local value = pick(after[from], before[to])
			if part > 0 then
				local further = pick(pick(after[from - 1], before[to - 1]), pick(after[from + 1], before[to + 1]))
				value += (pick(value, further) - value) * part
			end
			new[at] = value
			at += lines
		end
	end
	return new
end

--- How far to look for what comes onto a pixel, when it's spread and then blurred.
local function farFor(wider: number, higher: number, across: number, down: number): number
	return math.ceil(math.max(math.abs(wider), math.abs(higher))) + reach(math.max(across, down))
end

--- Has it go further on each side, or less far. All of it is in values and not in pixels.
local function widenPlane(plane: Plane, across: number, down: number, rest: () -> ())
	if across == 0 and down == 0 then
		return
	end
	local turned = widen(plane.values, plane.zero, plane.height, plane.width, across, rest)
	plane.values = widen(turned, plane.zero, plane.width, plane.height, down, rest)
end

--[=[
	Fills a layer with another, which was drawn so many times less wide and high, after that was spread and blurred. How far
	is in the pixels of that other one.
]=]
local function soften(
	onto: Layer,
	from: Layer,
	wide: number,
	high: number,
	wider: number,
	higher: number,
	across: number,
	down: number,
	linear: boolean,
	rest: () -> ()
)
	local picture, left, width = onto.pixels, onto.left, onto.width
	local fromX, fromY = left // wide, onto.top // high
	local small = {
		pixels = picture,
		left = fromX,
		top = fromY,
		width = math.ceil((left + width) / wide) - fromX,
		height = math.ceil((onto.top + onto.height) / high) - fromY,
	}
	local function blurred(plane: Plane): Plane
		widenPlane(plane, wider, higher, rest)
		plane.wide, plane.high = wide, high
		plane.left *= wide
		plane.top *= high
		blurPlane(plane, across, down, 0, 0, rest)
		return plane
	end
	local sole = soleColor(from, rest)
	local alphas = planeFor(from, small, 1, 1, wider, higher, across, down, 0)
	addAlphas(alphas, from, false, rest)
	blurred(alphas)
	local colors: Plane? = nil
	if not sole then
		local new = planeFor(from, small, 1, 1, wider, higher, across, down, vector.zero)
		setColors(new, from, linear, rest)
		colors = blurred(new)
	end

	local alphaLine, mixed = table.create(width, 0), {}
	local colorLine: Values?, mixedColors = if colors then {} else nil, {}
	for y = 0, onto.height - 1 do
		rest()
		row(alphas, left, onto.top + y, width, alphaLine, mixed)
		if colors and colorLine then
			row(colors, left, onto.top + y, width, colorLine, mixedColors)
		end
		write(picture, y * width * 4, width, alphaLine, colorLine, sole or 0, linear)
	end
end

--[=[ Lays the shadow of one layer over another. ]=]
local function cast(onto: Layer, from: Layer, shadow: Cast, rest: () -> ())
	local inner, solid, knockout = shadow.inner, shadow.solid, shadow.knockout
	local color, opacity = shadow.color, shadow.opacity / 255
	local wider, higher, across, down = shadow.wider, shadow.higher, shadow.across, shadow.down
	local wide, high = blockFor(across), blockFor(down)
	local movedX, movedY = math.floor(shadow.x), math.floor(shadow.y)
	local moved = {
		pixels = from.pixels,
		left = from.left + movedX,
		top = from.top + movedY,
		width = from.width,
		height = from.height,
	}
	local alphas = planeFor(moved, onto, wide, high, wider, higher, across, down, 0)
	addAlphas(alphas, moved, solid, rest)
	widenPlane(alphas, wider / wide, higher / high, rest)
	blurPlane(alphas, across / wide, down / high, (shadow.x - movedX) / wide, (shadow.y - movedY) / high, rest)

	local width = onto.width
	local line, mixed = table.create(width, 0), {}
	local isCut = inner or knockout
	local mix = pixels.mixerOf(shadow.linear)
	for y = onto.top, onto.top + onto.height - 1 do
		rest()
		row(alphas, onto.left, y, width, line, mixed)
		local at = (y - onto.top) * width * 4
		local own = (y - from.top) * from.width + onto.left - from.left
		local isBeside = y < from.top or y >= from.top + from.height
		for x = 1, width do
			local alpha = line[x]
			if isCut then
				local column = onto.left + x - 1 - from.left
				local under = if isBeside
						or column < 0
						or column >= from.width
					then 0
					else buffer.readu8(from.pixels, (own + x - 1) * 4 + 3)
				under = if solid then math.min(under * SOLID, 255) else under
				alpha = if inner then under - alpha else alpha * (1 - under / 255)
			end
			if alpha >= 0.5 then
				mix(onto.pixels, at, color, alpha * opacity)
			end
			at += 4
		end
	end
end

return { farFor = farFor, blockFor = blockFor, soften = soften, cast = cast }
