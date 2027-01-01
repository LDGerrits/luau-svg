--!strict
--!native
--!optimize 2
-- Works out how much of each pixel an area covers. Every edge says what it changes for the pixels right of it, so one walk
-- along a row adds up to what's covered. It's exact, not sampled, as long as no edges cross within a pixel.

export type Coverage = {
	width: number,
	height: number,
	--- What each pixel adds to the sum of its row. One column more than there are pixels, for an edge along the last.
	sums: buffer,
	--- A bit for each pixel that adds something.
	marks: buffer,
	--- The rows that have any.
	top: number,
	bottom: number,
	--- Called for each row and some edges, and may wait for the next frame.
	rest: () -> (),
}

--- Less is what's left of adding up, and not an edge.
local TINY = 1 / 1024
local EDGES_A_REST = 128

local function create(width: number, height: number, rest: () -> ()): Coverage
	return {
		width = width,
		height = height,
		sums = buffer.create((width + 2) * height * 4),
		marks = buffer.create((width + 31) // 32 * height * 4),
		top = height,
		bottom = -1,
		rest = rest,
	}
end

local function edge(into: Coverage, fromX: number, fromY: number, toX: number, toY: number)
	local side = 1
	if fromY > toY then
		fromX, fromY, toX, toY = toX, toY, fromX, fromY
		side = -1
	end
	local width, height = into.width, into.height
	if fromY == toY or toY <= 0 or fromY >= height then
		return
	end
	local slope = (toX - fromX) / (toY - fromY)
	if fromY < 0 then
		fromX -= slope * fromY
		fromY = 0
	end
	if toY > height then
		toX -= slope * (toY - height)
		toY = height
	end
	local least, most = math.min(fromX, toX), math.max(fromX, toX)
	if least >= width then
		return
	elseif most <= 0 then
		fromX, toX, slope = 0, 0, 0
	elseif least < 0 or most > width then
		local wall = if least < 0 then 0 else width
		local at = fromY + (wall - fromX) / slope
		if at > fromY and at < toY then
			if side == 1 then
				edge(into, fromX, fromY, wall, at)
				edge(into, wall, at, toX, toY)
			else
				edge(into, wall, at, fromX, fromY)
				edge(into, toX, toY, wall, at)
			end
			return
		end
		fromX, toX = math.clamp(fromX, 0, width), math.clamp(toX, 0, width)
	end

	local sums, marks = into.sums, into.marks
	local stride, markStride = (width + 2) * 4, (width + 31) // 32 * 4
	local first, last = math.floor(fromY), math.min(math.ceil(toY), height) - 1
	into.top = math.min(into.top, first)
	into.bottom = math.max(into.bottom, last)
	local x = fromX
	for row = first, last do
		local high = math.min(row + 1, toY) - math.max(row, fromY)
		local after = math.clamp(x + slope * high, 0, width)
		local left, right = if x < after then x else after, if x < after then after else x
		local much = high * side
		local pixel, finish = math.floor(left), math.ceil(right)
		local at, markAt = row * stride + pixel * 4, row * markStride
		if finish <= pixel + 1 then
			local share = (left + right) / 2 - pixel
			buffer.writef32(sums, at, buffer.readf32(sums, at) + much * (1 - share))
			buffer.writef32(sums, at + 4, buffer.readf32(sums, at + 4) + much * share)
			finish = pixel + 1
		else
			-- It goes through several pixels of this row: each gets what lies right of the edge in it, less what the ones
			-- before it got.
			local span = right - left
			local before = 0
			for column = pixel, finish - 1 do
				local from, to = math.max(column, left), math.min(column + 1, right)
				local now = ((from + to) / 2 - left) / span * (to - from) + (column + 1 - to)
				buffer.writef32(sums, at, buffer.readf32(sums, at) + much * (now - before))
				before = now
				at += 4
			end
			buffer.writef32(sums, at, buffer.readf32(sums, at) + much * (1 - before))
		end
		for column = pixel, math.min(finish, width - 1) do
			local word = markAt + column // 32 * 4
			buffer.writeu32(marks, word, bit32.bor(buffer.readu32(marks, word), bit32.lshift(1, column % 32)))
		end
		x = after
	end
end

--- An edge that has the middle of each pixel in or out, and so the whole pixel.
local function hardEdge(into: Coverage, fromX: number, fromY: number, toX: number, toY: number)
	local side = 1
	if fromY > toY then
		fromX, fromY, toX, toY = toX, toY, fromX, fromY
		side = -1
	end
	local width = into.width
	local first, last = math.max(math.ceil(fromY - 0.5), 0), math.min(math.ceil(toY - 0.5), into.height) - 1
	if first > last then
		return
	end
	local sums, marks = into.sums, into.marks
	local stride, markStride = (width + 2) * 4, (width + 31) // 32 * 4
	into.top = math.min(into.top, first)
	into.bottom = math.max(into.bottom, last)
	local slope = (toX - fromX) / (toY - fromY)
	for row = first, last do
		local column = math.max(math.ceil(fromX + slope * (row + 0.5 - fromY) - 0.5), 0)
		if column >= width then
			continue
		end
		local at, word = row * stride + column * 4, row * markStride + column // 32 * 4
		buffer.writef32(sums, at, buffer.readf32(sums, at) + side)
		buffer.writeu32(marks, word, bit32.bor(buffer.readu32(marks, word), bit32.lshift(1, column % 32)))
	end
end

--[=[
	Adds the area inside a loop of x and y in turn, moved by `a` to `f` onto the pixels. A `crisp` one has no pixels that are
	covered for a part.
]=]
local function add(
	into: Coverage,
	loop: { number },
	a: number,
	b: number,
	c: number,
	d: number,
	e: number,
	f: number,
	crisp: boolean?
)
	local count = #loop
	if count < 4 then
		return
	end
	local through = if crisp then hardEdge else edge
	local lastX, lastY = loop[count - 1], loop[count]
	local fromX, fromY = a * lastX + c * lastY + e, b * lastX + d * lastY + f
	for index = 1, count, 2 do
		local x, y = loop[index], loop[index + 1]
		local toX, toY = a * x + c * y + e, b * x + d * y + f
		through(into, fromX, fromY, toX, toY)
		if index % (EDGES_A_REST * 2) == 1 then
			into.rest()
		end
		fromX, fromY = toX, toY
	end
end

--[=[
	Calls `paint` for each stretch of pixels that's covered equally, with the first, how many, and how much from 0 to 1,
	and empties it for the next area.
]=]
local function sweep(into: Coverage, evenOdd: boolean, paint: (first: number, count: number, cover: number) -> ())
	local width, sums, marks = into.width, into.sums, into.marks
	local stride, words = (width + 2) * 4, (width + 31) // 32
	local rest = into.rest
	for row = into.top, into.bottom do
		rest()
		local sumAt, markAt, start = row * stride, row * words * 4, row * width
		local sum, cover, from = 0, 0, 0
		for word = 0, words - 1 do
			local bits = buffer.readu32(marks, markAt + word * 4)
			if bits == 0 then
				continue
			end
			buffer.writeu32(marks, markAt + word * 4, 0)
			while bits ~= 0 do
				local bit = bit32.countrz(bits)
				bits = bit32.band(bits, bits - 1)
				local x = word * 32 + bit
				if cover > TINY and x > from then
					paint(start + from, x - from, cover)
				end
				sum += buffer.readf32(sums, sumAt + x * 4)
				buffer.writef32(sums, sumAt + x * 4, 0)
				from = x
				cover = math.abs(sum)
				if evenOdd then
					cover %= 2
					if cover > 1 then
						cover = 2 - cover
					end
				end
				if cover > 1 - TINY then
					cover = 1
				end
			end
		end
		if cover > TINY and width > from then
			paint(start + from, width - from, cover)
		end
		buffer.writef32(sums, sumAt + width * 4, 0)
		buffer.writef32(sums, sumAt + width * 4 + 4, 0)
	end
	into.top, into.bottom = into.height, -1
end

return { create = create, add = add, sweep = sweep }
