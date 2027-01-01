--!strict
--!native
--!optimize 2
-- Colours in a buffer as an EditableImage takes them: red, green, blue and alpha, a byte each, not multiplied by alpha.
local types = require("./types")

type Paint = types.Paint
type Transform = types.Transform

--[=[ Lays a paint over a stretch of pixels that's covered so much. ]=]
export type Brush = (first: number, count: number, cover: number) -> ()

local OPAQUE = 0xFF000000
--- Into how many steps a gradient goes from its beginning to its end. In linear RGB the first ones are large.
local SHADES, LINEAR_SHADES = 255, 1023

--- How many steps linear RGB has on the way back to a byte. With fewer, dark colours would skip some.
local FINE = 8191

local function toLight(value: number): number
	return if value <= 0.04045 then value / 12.92 else ((value + 0.055) / 1.055) ^ 2.4
end

local function fromLight(light: number): number
	return if light <= 0.0031308 then light * 12.92 else 1.055 * light ^ (1 / 2.4) - 0.055
end

--- From a byte, and one more, to linear RGB.
local LIGHTS = table.create(256, 0)
for value = 0, 255 do
	LIGHTS[value + 1] = toLight(value / 255)
end

--- From each step of linear RGB to a byte.
local VALUES = buffer.create(FINE + 1)
for step = 0, FINE do
	buffer.writeu8(VALUES, step, math.round(fromLight(step / FINE) * 255))
end

local function packed(color: Color3, opacity: number): number
	return math.round(math.clamp(opacity, 0, 1) * 255) * 0x1000000
		+ math.round(math.clamp(color.B, 0, 1) * 255) * 0x10000
		+ math.round(math.clamp(color.G, 0, 1) * 255) * 0x100
		+ math.round(math.clamp(color.R, 0, 1) * 255)
end

--[=[ Lays a colour over the pixel at a byte. `alpha` is how much of it, from 0 to 1, whatever the colour says. ]=]
local function mix(pixels: buffer, at: number, color: number, alpha: number)
	local under = buffer.readu32(pixels, at)
	local had = bit32.rshift(under, 24)
	if had == 0 then
		buffer.writeu32(pixels, at, bit32.band(color, 0xFFFFFF) + (alpha * 255 + 0.5) // 1 * 0x1000000)
		return
	end
	local all = alpha + had / 255 * (1 - alpha)
	local share = alpha / all
	local red, green, blue = bit32.band(under, 0xFF), bit32.extract(under, 8, 8), bit32.extract(under, 16, 8)
	red += (bit32.band(color, 0xFF) - red) * share
	green += (bit32.extract(color, 8, 8) - green) * share
	blue += (bit32.extract(color, 16, 8) - blue) * share
	buffer.writeu32(
		pixels,
		at,
		(all * 255 + 0.5) // 1 * 0x1000000 + (blue + 0.5) // 1 * 65536 + (green + 0.5) // 1 * 256 + (red + 0.5) // 1
	)
end

--[=[ The same, mixed in linear RGB. ]=]
local function mixLinear(pixels: buffer, at: number, color: number, alpha: number)
	local under = buffer.readu32(pixels, at)
	local had = bit32.rshift(under, 24)
	if had == 0 or bit32.band(bit32.bxor(under, color), 0xFFFFFF) == 0 then
		mix(pixels, at, color, alpha)
		return
	end
	local all = alpha + had / 255 * (1 - alpha)
	local share = alpha / all
	local lights, values = LIGHTS, VALUES
	local red = lights[bit32.band(under, 0xFF) + 1]
	local green = lights[bit32.extract(under, 8, 8) + 1]
	local blue = lights[bit32.extract(under, 16, 8) + 1]
	red += (lights[bit32.band(color, 0xFF) + 1] - red) * share
	green += (lights[bit32.extract(color, 8, 8) + 1] - green) * share
	blue += (lights[bit32.extract(color, 16, 8) + 1] - blue) * share
	buffer.writeu32(
		pixels,
		at,
		(all * 255 + 0.5) // 1 * 0x1000000
			+ buffer.readu8(values, (blue * FINE + 0.5) // 1) * 65536
			+ buffer.readu8(values, (green * FINE + 0.5) // 1) * 256
			+ buffer.readu8(values, (red * FINE + 0.5) // 1)
	)
end

local function mixerOf(linear: boolean): (pixels: buffer, at: number, color: number, alpha: number) -> ()
	return if linear then mixLinear else mix
end

local function fill(pixels: buffer, from: number, to: number, value: number)
	local done = math.min(to - from, 32)
	for at = from, from + done - 4, 4 do
		buffer.writeu32(pixels, at, value)
	end
	while from + done < to do
		local more = math.min(done, to - from - done)
		buffer.copy(pixels, from + done, pixels, from, more)
		done += more
	end
end

local function stretch(pixels: buffer, first: number, count: number, cover: number, color: number)
	local from, to = first * 4, (first + count) * 4
	local alpha = bit32.rshift(color, 24) / 255 * cover
	if alpha == 1 then
		fill(pixels, from, to, color)
	elseif alpha > 0 then
		for at = from, to - 4, 4 do
			mix(pixels, at, color, alpha)
		end
	end
end

local function flat(pixels: buffer, color: Color3, opacity: number): (Brush, boolean)
	local all = packed(color, opacity)
	return function(first, count, cover)
		stretch(pixels, first, count, cover, all)
	end, all >= 0x1000000
end

--[=[
	Gives every pixel a colour that can't be seen. Roblox mixes neighbours when it shows a picture at another size, these
	too, so black ones would put a dark rim round everything.
]=]
local function clear(pixels: buffer, color: Color3)
	fill(pixels, 0, buffer.len(pixels), packed(color, 0))
end

local function nothing() end

local function same(part: number): number
	return part
end

local function shadesOf(
	stops: { types.Stop },
	colorOf: (types.Color) -> Color3,
	opacity: number,
	linear: boolean
): ({ number }, boolean)
	local last = if linear then LINEAR_SHADES else SHADES
	local into, back = if linear then toLight else same, if linear then fromLight else same
	local shades = table.create(last + 1, 0)
	local isOpaque = true
	local shade = 0
	local function goTo(till: number, from: types.Stop, to: types.Stop)
		local one, other = colorOf(from.stopColor), colorOf(to.stopColor)
		local red, green, blue = into(one.R), into(one.G), into(one.B)
		local toRed, toGreen, toBlue = into(other.R) - red, into(other.G) - green, into(other.B) - blue
		local much = (from.stopOpacity or 1) * opacity
		local toMuch = (to.stopOpacity or 1) * opacity - much
		local long = to.offset - from.offset
		while shade <= last and shade / last < till do
			local between = if long > 0 then math.clamp((shade / last - from.offset) / long, 0, 1) else 0
			local alpha = (math.clamp(much + toMuch * between, 0, 1) * 255 + 0.5) // 1
			isOpaque = isOpaque and alpha == 255
			shade += 1
			shades[shade] = alpha * 0x1000000
				+ (math.clamp(back(blue + toBlue * between), 0, 1) * 255 + 0.5) // 1 * 0x10000
				+ (math.clamp(back(green + toGreen * between), 0, 1) * 255 + 0.5) // 1 * 0x100
				+ (math.clamp(back(red + toRed * between), 0, 1) * 255 + 0.5) // 1
		end
	end
	goTo(stops[1].offset, stops[1], stops[1])
	for index = 2, #stops do
		goTo(stops[index].offset, stops[index - 1], stops[index])
	end
	goTo(math.huge, stops[#stops], stops[#stops])
	return shades, isOpaque
end

local function brush(
	pixels: buffer,
	width: number,
	paint: Paint,
	colorOf: (types.Color) -> Color3,
	opacity: number,
	onto: Transform
): (Brush, boolean)
	if type(paint) ~= "table" then
		return flat(pixels, colorOf(paint :: types.Color), opacity)
	end
	local stops = paint.stops
	if #stops == 0 then
		return nothing, false
	end
	local function final(): (Brush, boolean)
		return flat(pixels, colorOf(stops[#stops].stopColor), (stops[#stops].stopOpacity or 1) * opacity)
	end
	if #stops == 1 then
		return final()
	end
	local a, b, c, d, e, f = onto[1], onto[2], onto[3], onto[4], onto[5], onto[6]
	local own = paint.gradientTransform
	if own then
		a, b, c, d, e, f =
			a * own[1] + c * own[2],
			b * own[1] + d * own[2],
			a * own[3] + c * own[4],
			b * own[3] + d * own[4],
			a * own[5] + c * own[6] + e,
			b * own[5] + d * own[6] + f
	end
	local size = a * d - b * c
	if math.abs(size) < 1e-12 then
		return final()
	end
	-- From the middle of a pixel back to the gradient's own places.
	local ia, ib, ic, id = d / size, -b / size, -c / size, a / size
	local ie, jf = -(ia * (e - 0.5) + ic * (f - 0.5)), -(ib * (e - 0.5) + id * (f - 0.5))

	local shades, isOpaque = shadesOf(stops, colorOf, opacity, paint.colorInterpolation == "linearRGB")
	local last = #shades - 1
	local spread = paint.spreadMethod or "pad"
	local isSimple = isOpaque and spread == "pad"
	local function put(at: number, part: number, cover: number)
		if spread == "repeat" then
			part %= 1
		elseif spread == "reflect" then
			part %= 2
			if part > 1 then
				part = 2 - part
			end
		end
		local color = shades[math.round(math.clamp(part, 0, 1) * last) + 1]
		local alpha = bit32.rshift(color, 24) / 255 * cover
		if alpha == 1 then
			buffer.writeu32(pixels, at, color)
		elseif alpha > 0 then
			mix(pixels, at, color, alpha)
		end
	end

	if paint.type == "linear" then
		local alongX, alongY = paint.x2 - paint.x1, paint.y2 - paint.y1
		local long = alongX * alongX + alongY * alongY
		if long == 0 then
			return final()
		end
		local right, down = (ia * alongX + ib * alongY) / long, (ic * alongX + id * alongY) / long
		local start = ((ie - paint.x1) * alongX + (jf - paint.y1) * alongY) / long
		-- Straight down, as most go: a row has one colour.
		if math.abs(right) * width * last < 0.5 and spread == "pad" then
			return function(first, count, cover)
				local part = math.clamp(start + down * (first // width), 0, 1)
				stretch(pixels, first, count, cover, shades[math.round(part * last) + 1])
			end,
				isOpaque
		end
		return function(first, count, cover)
			local row = first // width
			local part = start + down * row + right * (first - row * width)
			if isSimple and cover == 1 then
				local shade, more = part * last + 1.5, right * last
				for at = first * 4, (first + count - 1) * 4, 4 do
					buffer.writeu32(pixels, at, shades[math.clamp(shade // 1, 1, last + 1)])
					shade += more
				end
				return
			end
			for at = first * 4, (first + count - 1) * 4, 4 do
				put(at, part, cover)
				part += right
			end
		end,
			isOpaque
	end

	local toX, toY, toR = paint.cx, paint.cy, paint.r
	if toR <= 0 then
		return final()
	end
	local fromX, fromY, fromR = paint.fx or toX, paint.fy or toY, paint.fr or 0
	-- A circle that grows from the one to the other: the largest one that a place is on says how far along that is.
	local moveX, moveY, grow = toX - fromX, toY - fromY, toR - fromR
	local square = moveX * moveX + moveY * moveY - grow * grow
	local isNested = square < 0
	local isRound = moveX == 0 and moveY == 0 and fromR == 0
	return function(first, count, cover)
		local row = first // width
		local column = first - row * width
		local x, y = ia * column + ic * row + ie - fromX, ib * column + id * row + jf - fromY
		if isRound and isSimple and cover == 1 then
			local each = last / toR
			for at = first * 4, (first + count - 1) * 4, 4 do
				local shade = (math.sqrt(x * x + y * y) * each + 1.5) // 1
				buffer.writeu32(pixels, at, shades[if shade > last then last + 1 else shade])
				x += ia
				y += ib
			end
			return
		end
		for at = first * 4, (first + count - 1) * 4, 4 do
			local half = x * moveX + y * moveY + fromR * grow
			local rest = x * x + y * y - fromR * fromR
			local part: number? = nil
			if math.abs(square) < 1e-9 then
				if half ~= 0 then
					part = rest / (2 * half)
				end
			else
				local under = half * half - square * rest
				if under >= 0 then
					local root = math.sqrt(under)
					local one, other = (half + root) / square, (half - root) / square
					local most, least = math.max(one, other), math.min(one, other)
					part = if fromR + most * grow >= 0 then most else least
				end
			end
			if part and fromR + part * grow >= 0 then
				put(at, part, cover)
			end
			x += ia
			y += ib
		end
	end,
		isOpaque and isNested
end

--- Bytes between two rests.
local STRETCH = 4096

--[=[ A part of the picture that's drawn by itself first. `left` and `top` say where it goes. ]=]
export type Layer = { pixels: buffer, width: number, height: number, left: number, top: number }

local function layer(left: number, top: number, width: number, height: number): Layer
	return { pixels = buffer.create(width * height * 4), width = width, height = height, left = left, top = top }
end

--[=[ Lays one over the other, where they meet. ]=]
local function lay(under: Layer, over: Layer, opacity: number, linear: boolean, rest: () -> ())
	local onto, from, mixed = under.pixels, over.pixels, mixerOf(linear)
	local left, right = math.max(under.left, over.left), math.min(under.left + under.width, over.left + over.width)
	local top, bottom = math.max(under.top, over.top), math.min(under.top + under.height, over.top + over.height)
	for row = top, bottom - 1 do
		rest()
		local at = ((row - under.top) * under.width + left - under.left) * 4
		local start = ((row - over.top) * over.width + left - over.left) * 4
		for other = start, start + (right - left) * 4 - 4, 4 do
			local color = buffer.readu32(from, other)
			if color >= OPAQUE and opacity == 1 then
				buffer.writeu32(onto, at, color)
			elseif color >= 0x1000000 then
				mixed(onto, at, color, bit32.rshift(color, 24) / 255 * opacity)
			end
			at += 4
		end
	end
end

--[=[ Fills a layer with another that was drawn straight. `back` is where a place on the one is on the other. ]=]
local function turn(onto: Layer, from: Layer, back: Transform, rest: () -> ())
	local picture, width, height = from.pixels, from.width, from.height
	local a, b, c, d, e, f = back[1], back[2], back[3], back[4], back[5], back[6]
	for row = 0, onto.height - 1 do
		rest()
		local overX, overY = onto.left + 0.5, onto.top + row + 0.5
		local x = a * overX + c * overY + e - from.left - 0.5
		local y = b * overX + d * overY + f - from.top - 0.5
		for at = row * onto.width * 4, (row + 1) * onto.width * 4 - 4, 4 do
			local left, top = x // 1, y // 1
			local right, down = x - left, y - top
			local isIn = left >= 0 and left < width - 1 and top >= 0 and top < height - 1
			local first = if isIn then buffer.readu32(picture, (top * width + left) * 4) else 0
			if
				isIn
				and first == buffer.readu32(picture, (top * width + left) * 4 + 4)
				and first == buffer.readu32(picture, ((top + 1) * width + left) * 4)
				and first == buffer.readu32(picture, ((top + 1) * width + left) * 4 + 4)
			then
				buffer.writeu32(onto.pixels, at, first)
			elseif left >= -1 and left < width and top >= -1 and top < height then
				local red, green, blue, alpha = 0, 0, 0, 0
				for corner = 0, 3 do
					local column, line = left + corner % 2, top + corner // 2
					if column < 0 or column >= width or line < 0 or line >= height then
						continue
					end
					local color = buffer.readu32(picture, (line * width + column) * 4)
					local much = bit32.rshift(color, 24)
						* (if column == left then 1 - right else right)
						* (if line == top then 1 - down else down)
					red += bit32.band(color, 0xFF) * much
					green += bit32.extract(color, 8, 8) * much
					blue += bit32.extract(color, 16, 8) * much
					alpha += much
				end
				if alpha >= 0.5 then
					buffer.writeu32(
						onto.pixels,
						at,
						(alpha + 0.5) // 1 * 0x1000000
							+ (blue / alpha + 0.5) // 1 * 0x10000
							+ (green / alpha + 0.5) // 1 * 0x100
							+ (red / alpha + 0.5) // 1
					)
				end
			end
			x += a
			y += b
		end
	end
end

local function hide(pixels: buffer, mask: buffer, by: "alpha" | "luminance" | "linearLuminance", rest: () -> ())
	local size = buffer.len(pixels)
	local byLuminance = by ~= "alpha"
	local whole = if byLuminance then 0xFFFFFFFF else OPAQUE
	local lights = if by == "linearLuminance" then LIGHTS else nil
	for from = 0, size - 4, STRETCH do
		rest()
		for at = from, math.min(from + STRETCH, size) - 4, 4 do
			local seen = buffer.readu32(mask, at)
			if seen >= whole then
				continue
			end
			local color = buffer.readu32(pixels, at)
			if color < 0x1000000 then
				continue
			end
			local much = bit32.rshift(seen, 24)
			if byLuminance and much > 0 then
				local red, green, blue = bit32.band(seen, 0xFF), bit32.extract(seen, 8, 8), bit32.extract(seen, 16, 8)
				much *= if lights
					then 0.2126 * lights[red + 1] + 0.7152 * lights[green + 1] + 0.0722 * lights[blue + 1]
					else (0.2126 * red + 0.7152 * green + 0.0722 * blue) / 255
			end
			local left = (bit32.rshift(color, 24) * much / 255 + 0.5) // 1
			buffer.writeu32(pixels, at, if left > 0 then bit32.band(color, 0xFFFFFF) + left * 0x1000000 else 0)
		end
	end
end

export type Marks = { bits: buffer, words: number, width: number, height: number }

local function marksFor(width: number, height: number): Marks
	local words = (width + 31) // 32
	return { bits = buffer.create(words * height * 4), words = words, width = width, height = height }
end

local function mark(marks: Marks, first: number, count: number)
	local row = first // marks.width
	local from = first - row * marks.width
	local to = from + count - 1
	local bits = marks.bits
	local at, last = (row * marks.words + from // 32) * 4, (row * marks.words + to // 32) * 4
	local left, right = bit32.lshift(0xFFFFFFFF, from % 32), bit32.rshift(0xFFFFFFFF, 31 - to % 32)
	if at == last then
		buffer.writeu32(bits, at, bit32.bor(buffer.readu32(bits, at), bit32.band(left, right)))
		return
	end
	buffer.writeu32(bits, at, bit32.bor(buffer.readu32(bits, at), left))
	for word = at + 4, last - 4, 4 do
		buffer.writeu32(bits, word, 0xFFFFFFFF)
	end
	buffer.writeu32(bits, last, bit32.bor(buffer.readu32(bits, last), right))
end

local function marksOf(pixels: buffer, width: number, height: number, leastPixel: number, rest: () -> ()): Marks
	local marks = marksFor(width, height)
	local at = 0
	for row = 0, height - 1 do
		rest()
		for word = row * marks.words * 4, (row + 1) * marks.words * 4 - 4, 4 do
			local bits = 0
			for bit = 0, math.min(32, (row + 1) * width - at // 4) - 1 do
				if buffer.readu32(pixels, at) >= leastPixel then
					bits += bit32.lshift(1, bit)
				end
				at += 4
			end
			buffer.writeu32(marks.bits, word, bits)
		end
	end
	return marks
end

--[=[ Gives pixels that show nothing the colour beside them, for the same reason as `clear`. ]=]
local function bleed(pixels: buffer, marks: Marks, rest: () -> ())
	local bits, words, width, height = marks.bits, marks.words, marks.width, marks.height
	local function copy(to: number, word: number, todo: number, way: number)
		while todo ~= 0 do
			local at = to + (word * 32 + bit32.countrz(todo)) * 4
			buffer.writeu32(pixels, at, bit32.band(buffer.readu32(pixels, at + way), 0xFFFFFF))
			todo = bit32.band(todo, todo - 1)
		end
	end
	for row = 0, height - 1 do
		rest()
		local before, here = 0, buffer.readu32(bits, row * words * 4)
		for word = 0, words - 1 do
			local at = (row * words + word) * 4
			local after = if word < words - 1 then buffer.readu32(bits, at + 4) else 0
			local empty = bit32.bnot(here)
			if word == words - 1 then
				empty = bit32.band(empty, bit32.rshift(0xFFFFFFFF, words * 32 - width))
			end
			if empty ~= 0 then
				local left = bit32.band(empty, bit32.lshift(here, 1) + bit32.rshift(before, 31))
				empty -= left
				local right = bit32.band(empty, bit32.rshift(here, 1) + bit32.lshift(after, 31))
				empty -= right
				local up = if row > 0 then bit32.band(empty, buffer.readu32(bits, at - words * 4)) else 0
				empty -= up
				local down = if row < height - 1 then bit32.band(empty, buffer.readu32(bits, at + words * 4)) else 0
				if left + right + up + down > 0 then
					local to = row * width * 4
					copy(to, word, left, -4)
					copy(to, word, right, 4)
					copy(to, word, up, -width * 4)
					copy(to, word, down, width * 4)
				end
			end
			before, here = here, after
		end
	end
end

return {
	flat = flat,
	brush = brush,
	clear = clear,
	packed = packed,
	mixerOf = mixerOf,
	LIGHTS = LIGHTS,
	VALUES = VALUES,
	FINE = FINE,
	layer = layer,
	lay = lay,
	turn = turn,
	hide = hide,
	marksFor = marksFor,
	mark = mark,
	marksOf = marksOf,
	bleed = bleed,
}
