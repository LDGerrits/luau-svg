--!strict
--!native
--!optimize 2
-- Turns a line with a width into the loops around it. All of them go round the same way, so where they lie over each
-- other, or over themselves, they never cancel out.
local path = require("./path")

type Contour = path.Contour

export type Pen = {
	width: number,
	cap: "butt" | "round" | "square",
	join: "miter" | "round" | "bevel",
	miterLimit: number,
}

local MOST_DASHES = 4096
local CORNERS_A_REST = 64

--[=[ The corners without those in the same place, and the way and length to the next one. ]=]
type Trail = {
	count: number,
	xs: { number },
	ys: { number },
	smooth: { [number]: boolean },
	--- These are for the line that leaves each corner.
	wayX: { number },
	wayY: { number },
	length: { number },
	closed: boolean,
}

local function trailOf(contour: Contour, near: number): Trail
	local points, smooth = contour.points, contour.smooth
	local xs: { number }, ys: { number }, bends: { [number]: boolean } = {}, {}, {}
	local count = 0
	for index = 1, #points // 2 do
		local x, y = points[index * 2 - 1], points[index * 2]
		if count == 0 or math.abs(x - xs[count]) > near or math.abs(y - ys[count]) > near then
			count += 1
			xs[count], ys[count], bends[count] = x, y, smooth[index] or false
		elseif not smooth[index] then
			bends[count] = false
		end
	end
	local closed = contour.closed
	while closed and count > 1 and math.abs(xs[1] - xs[count]) <= near and math.abs(ys[1] - ys[count]) <= near do
		count -= 1
	end
	local wayX, wayY, length = table.create(count, 0), table.create(count, 0), table.create(count, 0)
	for index = 1, if closed then count else count - 1 do
		local after = index % count + 1
		local x, y = xs[after] - xs[index], ys[after] - ys[index]
		local long = math.sqrt(x * x + y * y)
		if long > 0 then
			wayX[index], wayY[index], length[index] = x / long, y / long, long
		end
	end
	return {
		count = count,
		xs = xs,
		ys = ys,
		smooth = bends,
		wayX = wayX,
		wayY = wayY,
		length = length,
		closed = closed,
	}
end

--- How far it turns at a corner.
local function turnAt(trail: Trail, before: number, after: number): number
	local wayX, wayY = trail.wayX, trail.wayY
	return math.atan2(
		wayX[before] * wayY[after] - wayY[before] * wayX[after],
		wayX[before] * wayX[after] + wayY[before] * wayY[after]
	)
end

--- Which way the curve goes that a line stands for, at a `part` of that line. The line itself only goes that way halfway.
local function wayAt(trail: Trail, at: number, part: number): (number, number)
	local count, length = trail.count, trail.length
	local before, after = (at - 2) % count + 1, at % count + 1
	local starts: number?, ends: number? = nil, nil
	if trail.smooth[at] then
		starts = turnAt(trail, before, at) * length[at] / (length[at] + length[before])
	end
	if trail.smooth[after] then
		ends = turnAt(trail, at, after) * length[at] / (length[at] + length[after])
	end
	local turn = (ends or starts or 0) * part - (starts or ends or 0) * (1 - part)
	local cos, sin, x, y = math.cos(turn), math.sin(turn), trail.wayX[at], trail.wayY[at]
	return x * cos - y * sin, x * sin + y * cos
end

--[=[
	The loops around a line. `tolerance` is how far they may stay from being round. `rest` is called all the way through, and
	may wait for the next frame.
]=]
local function outline(contour: Contour, pen: Pen, tolerance: number, rest: () -> ()): { { number } }
	local half = pen.width / 2
	local cap, join = pen.cap, pen.join
	local trail = trailOf(contour, half * 1e-4)
	local count, xs, ys, length = trail.count, trail.xs, trail.ys, trail.length
	local stepMost = 2 * math.acos(math.clamp(1 - tolerance / half, 0, 1))

	local loop: { number } = {}
	local size = 0
	local function add(x: number, y: number)
		loop[size + 1] = x
		loop[size + 2] = y
		size += 2
	end

	--- From one side of a point to another around it, both included.
	local function round(x: number, y: number, fromX: number, fromY: number, turn: number)
		local steps = math.max(1, math.ceil(turn / stepMost))
		local from = math.atan2(fromY, fromX)
		for step = 0, steps do
			local angle = from + turn * step / steps
			add(x + half * math.cos(angle), y + half * math.sin(angle))
		end
	end

	if count == 1 then
		-- A dot, unless it's only somewhere the pen was put down.
		if (#contour.points > 2 or contour.closed) and cap ~= "butt" then
			local x, y = xs[1], ys[1]
			if cap == "round" then
				round(x, y, half, 0, 2 * math.pi)
			else
				loop = { x - half, y - half, x + half, y - half, x + half, y + half, x - half, y + half }
			end
			return { loop }
		end
		return {}
	end

	--- Along the left of a corner, coming in one way and leaving the other.
	local function corner(index: number, inX: number, inY: number, outX: number, outY: number, shortest: number)
		if index % CORNERS_A_REST == 0 then
			rest()
		end
		local x, y = xs[index], ys[index]
		local cross, dot = inX * outY - inY * outX, inX * outX + inY * outY
		local fromX, fromY, toX, toY = inY * half, -inX * half, outY * half, -outX * half
		local far = 1 + dot
		if cross <= 0 and dot > -0.999 then
			if -cross * half / far < shortest / 2 then
				add(x + (fromX + toX) / far, y + (fromY + toY) / far)
			else
				add(x + fromX, y + fromY)
				add(x, y)
				add(x + toX, y + toY)
			end
		elseif trail.smooth[index] or join == "round" then
			round(x, y, fromX, fromY, math.abs(math.atan2(cross, dot)))
		elseif join == "miter" and far > 1e-6 and 2 / far <= pen.miterLimit * pen.miterLimit then
			add(x + (fromX + toX) / far, y + (fromY + toY) / far)
		else
			add(x + fromX, y + fromY)
			add(x + toX, y + toY)
		end
	end

	local wayX, wayY = trail.wayX, trail.wayY
	local function forwards(first: number, last: number)
		for index = first, last do
			local before = (index - 2) % count + 1
			corner(index, wayX[before], wayY[before], wayX[index], wayY[index], math.min(length[before], length[index]))
		end
	end
	local function backwards(first: number, last: number)
		for index = first, last, -1 do
			local before = (index - 2) % count + 1
			corner(
				index,
				-wayX[index],
				-wayY[index],
				-wayX[before],
				-wayY[before],
				math.min(length[before], length[index])
			)
		end
	end

	if trail.closed then
		forwards(1, count)
		local other = loop
		loop, size = {}, 0
		backwards(count, 1)
		return { other, loop }
	end

	local function finish(index: number, x: number, y: number)
		local atX, atY = xs[index], ys[index]
		local sideX, sideY = y * half, -x * half
		if cap == "round" then
			round(atX, atY, sideX, sideY, math.pi)
			return
		end
		local pastX, pastY = atX, atY
		if cap == "square" then
			pastX += x * half
			pastY += y * half
		end
		add(pastX + sideX, pastY + sideY)
		add(pastX - sideX, pastY - sideY)
	end
	local starts, ends = contour.starts, contour.ends
	local startX, startY = wayAt(trail, 1, 0)
	local endX, endY = wayAt(trail, count - 1, 1)
	if starts then
		startX, startY = starts.X, starts.Y
	end
	if ends then
		endX, endY = ends.X, ends.Y
	end
	forwards(2, count - 1)
	finish(count, endX, endY)
	backwards(count - 1, 2)
	finish(1, -startX, -startY)
	return { loop }
end

--[=[ The pieces that dashes leave of a line. ]=]
local function dashed(contour: Contour, dashes: { number }, offset: number, rest: () -> ()): { Contour }
	local pattern = if #dashes % 2 == 1
		then table.move(dashes, 1, #dashes, #dashes + 1, table.clone(dashes))
		else dashes
	local whole = 0
	for _, dash in pattern do
		if dash < 0 then
			return { contour }
		end
		whole += dash
	end
	local trail = trailOf(contour, 0)
	local count = trail.count
	local total = 0
	for _, long in trail.length do
		total += long
	end
	if whole <= 0 or count < 2 or total / whole * #pattern > MOST_DASHES then
		return { contour }
	end

	local index, left = 1, offset % whole
	while left > 0 and left >= pattern[index] do
		left -= pattern[index]
		index = index % #pattern + 1
	end
	left = pattern[index] - left

	local pieces: { Contour } = {}
	local piece: Contour? = nil
	local function put(x: number, y: number, isSmooth: boolean)
		local onto = piece :: Contour
		table.insert(onto.points, x)
		table.insert(onto.points, y)
		onto.smooth[#onto.points // 2] = isSmooth
	end
	local function start(x: number, y: number, way: Vector2)
		local new: Contour = { points = {}, smooth = {}, closed = false, starts = way, ends = nil }
		piece = new
		table.insert(pieces, new)
		put(x, y, false)
	end

	local startsOn = index % 2 == 1
	if startsOn then
		start(trail.xs[1], trail.ys[1], Vector2.new(wayAt(trail, 1, 0)))
	end
	for from = 1, if trail.closed then count else count - 1 do
		rest()
		local x, y, wayX, wayY, long =
			trail.xs[from], trail.ys[from], trail.wayX[from], trail.wayY[from], trail.length[from]
		local gone = 0
		while long - gone > left do
			rest()
			gone += left
			local atX, atY = x + wayX * gone, y + wayY * gone
			local way = Vector2.new(wayAt(trail, from, gone / long))
			if index % 2 == 1 then
				-- A dot needs some length to know which way it lies.
				local more = if left == 0 then whole * 1e-4 else 0
				put(atX + wayX * more, atY + wayY * more, false);
				(piece :: Contour).ends = way
				piece = nil
			else
				start(atX, atY, way)
			end
			index = index % #pattern + 1
			left = pattern[index]
		end
		left -= long - gone
		if piece then
			local after = from % count + 1
			put(trail.xs[after], trail.ys[after], trail.smooth[after] or false)
		end
	end
	if trail.closed and startsOn and piece and piece ~= pieces[1] then
		-- The last one runs on into the first.
		local first = pieces[1]
		for at = 2, #first.points // 2 do
			put(first.points[at * 2 - 1], first.points[at * 2], first.smooth[at] or false)
		end
		piece.ends = first.ends
		table.remove(pieces, 1)
	end
	return pieces
end

return { outline = outline, dashed = dashed }
