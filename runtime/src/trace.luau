--!strict
--!native
--!optimize 2
local pixels = require("./pixels")

local EDGE_ALPHA = 80
local OUTSIDE = 0.5 - EDGE_ALPHA / 255
local SHRINKS, GROWS = 0.5, -0.53
local SMOOTHS = { SHRINKS, GROWS, SHRINKS, GROWS }

local TOP, RIGHT, BOTTOM, LEFT = 1, 2, 3, 4
local TOP_LEFT, TOP_RIGHT, BOTTOM_RIGHT, BOTTOM_LEFT = 1, 2, 4, 8
local WAYS_BY_CORNERS: { { number } } = {
	{ TOP, LEFT },
	{ RIGHT, TOP },
	{ RIGHT, LEFT },
	{ BOTTOM, RIGHT },
	{ TOP, LEFT, BOTTOM, RIGHT },
	{ BOTTOM, TOP },
	{ BOTTOM, LEFT },
	{ LEFT, BOTTOM },
	{ TOP, BOTTOM },
	{ RIGHT, TOP, LEFT, BOTTOM },
	{ RIGHT, BOTTOM },
	{ LEFT, RIGHT },
	{ TOP, RIGHT },
	{ LEFT, TOP },
}

local function leftSideOf(pixel: number): number
	return pixel * 2
end

local function topSideOf(pixel: number): number
	return pixel * 2 + 1
end

local function smoothed(loop: { number }): { number }
	local length = #loop
	for _, part in SMOOTHS do
		local new = table.create(length, 0)
		for at, value in loop do
			local before = loop[if at > 2 then at - 2 else at - 2 + length]
			local behind = loop[if at + 2 <= length then at + 2 else at + 2 - length]
			new[at] = value + part * ((before + behind) / 2 - value)
		end
		loop = new
	end
	return loop
end

local function trace(picture: buffer, width: number, height: number, rest: () -> ()): { { number } }
	local marks = pixels.marksOf(picture, width, height, EDGE_ALPHA * 0x1000000, rest)
	local function wordAt(word: number, row: number): number
		if row < 0 or row >= height or word >= marks.words then
			return 0
		end
		return buffer.readu32(marks.bits, (row * marks.words + word) * 4)
	end

	local across = width + 1
	local after: { [number]: number } = {}
	for row = 0, height do
		rest()
		local aboveBefore, belowBefore = 0, 0
		for word = 0, width // 32 do
			local above, below = wordAt(word, row - 1), wordAt(word, row)
			local aboveLeft = bit32.lshift(above, 1) + bit32.rshift(aboveBefore, 31)
			local belowLeft = bit32.lshift(below, 1) + bit32.rshift(belowBefore, 31)
			local todo = bit32.band(
				bit32.bor(above, below, aboveLeft, belowLeft),
				bit32.bnot(bit32.band(above, below, aboveLeft, belowLeft))
			)
			while todo ~= 0 do
				local bit = bit32.countrz(todo)
				todo = bit32.band(todo, todo - 1)
				local which = bit32.extract(aboveLeft, bit) * TOP_LEFT
					+ bit32.extract(above, bit) * TOP_RIGHT
					+ bit32.extract(below, bit) * BOTTOM_RIGHT
					+ bit32.extract(belowLeft, bit) * BOTTOM_LEFT
				local last = row * across + word * 32 + bit
				local way = WAYS_BY_CORNERS[which]
				for from = 1, #way, 2 do
					local sides = { way[from], way[from + 1] }
					for index, side in sides do
						sides[index] = if side == TOP
							then leftSideOf(last - across)
							elseif side == BOTTOM then leftSideOf(last)
							elseif side == LEFT then topSideOf(last - 1)
							else topSideOf(last)
					end
					after[sides[1]] = sides[2]
				end
			end
			aboveBefore, belowBefore = above, below
		end
	end

	local function shown(x: number, y: number): number
		if x < 0 or x >= width or y < 0 or y >= height then
			return 0
		end
		return buffer.readu8(picture, (y * width + x) * 4 + 3)
	end
	local loops: { { number } } = {}
	while true do
		local side = next(after)
		if not side then
			return loops
		end
		rest()
		local loop: { number } = {}
		while side do
			local to = after[side]
			if not to then
				break
			end
			after[side] = nil
			local last = side // 2
			local y = last // across
			local x = last - y * across
			local isTop = side == topSideOf(last)
			local one, other = if isTop then shown(x, y - 1) else shown(x - 1, y), shown(x, y)
			local part = (EDGE_ALPHA - one) / (other - one) - 0.5
			table.insert(loop, if isTop then x + 0.5 else x + part)
			table.insert(loop, if isTop then y + part else y + 0.5)
			side = to
		end
		table.insert(loops, smoothed(loop))
	end
end

return { trace = trace, OUTSIDE = OUTSIDE }
