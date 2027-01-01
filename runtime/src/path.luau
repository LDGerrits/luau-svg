--!strict
--!native
--!optimize 2
-- Reads the `d` of a path into the corners of straight lines, close enough together to look like its curves.

--[=[
	One stretch of a path. `points` holds x and y in turn. `smooth[i]` says that the i-th point is halfway a curve, where
	a line bends without having a corner.
]=]
export type Contour = {
	points: { number },
	smooth: { [number]: boolean },
	closed: boolean,
	--- Which way the line goes at its ends, when that's known better than the points say.
	starts: Vector2?,
	ends: Vector2?,
}

local ARGUMENTS: { [string]: number } = { M = 2, L = 2, H = 1, V = 1, C = 6, S = 4, Q = 4, T = 2, A = 7, Z = 0 }
--- More would never be seen, and an endless path shouldn't hang the game.
local MOST_STEPS = 256
local COMMANDS_A_REST = 32

local function fail(d: string, at: number, what: string): never
	error(`{what} at character {at} of the path "{if #d > 60 then `{string.sub(d, 1, 60)}…` else d}"`, 0)
end

local function numberAt(d: string, at: number): (number?, number)
	local first = string.find(d, "[^%s,]", at)
	if not first then
		return nil, at
	end
	local _, last = string.find(d, "^[+-]?%d*%.?%d*", first)
	local _, power = string.find(d, "^[eE][+-]?%d+", last :: number + 1)
	local stop = power or last :: number
	return tonumber(string.sub(d, first, stop)), stop + 1
end

--- The two flags of an arc may be written without anything between them.
local function flagAt(d: string, at: number): (number?, number)
	local _, stop, flag = string.find(d, "^[%s,]*([01])", at)
	if not stop then
		return nil, at
	end
	return tonumber(flag), stop :: number + 1
end

--[=[
	`tolerance` is how far a straight line may stay from the curve it stands for, in the path's own units. `rest` is called all
	the way through, and may wait for the next frame.
]=]
local function read(d: string, tolerance: number, rest: () -> ()): { Contour }
	local contours: { Contour } = {}
	local points: { number } = {}
	local smooth: { [number]: boolean } = {}
	local contour: Contour? = nil
	local startX, startY, x, y = 0, 0, 0, 0
	-- Where the next smooth curve takes its first handle from.
	local handleX, handleY = 0, 0
	local before = ""

	local function begin()
		if contour then
			return
		end
		points, smooth = { x, y }, {}
		local new: Contour = { points = points, smooth = smooth, closed = false }
		contour = new
		table.insert(contours, new)
		startX, startY = x, y
	end

	local function line(toX: number, toY: number)
		begin()
		table.insert(points, toX)
		table.insert(points, toY)
		x, y = toX, toY
	end

	local function cubic(x1: number, y1: number, x2: number, y2: number, toX: number, toY: number)
		begin()
		local bend = math.max(
			math.sqrt((x - 2 * x1 + x2) ^ 2 + (y - 2 * y1 + y2) ^ 2),
			math.sqrt((x1 - 2 * x2 + toX) ^ 2 + (y1 - 2 * y2 + toY) ^ 2)
		)
		local steps = math.clamp(math.ceil(math.sqrt(0.75 * bend / tolerance)), 1, MOST_STEPS)
		local count = #points // 2
		for step = 1, steps - 1 do
			local t = step / steps
			local s = 1 - t
			local a, b, c, e = s * s * s, 3 * s * s * t, 3 * s * t * t, t * t * t
			count += 1
			points[count * 2 - 1] = a * x + b * x1 + c * x2 + e * toX
			points[count * 2] = a * y + b * y1 + c * y2 + e * toY
			smooth[count] = true
		end
		points[count * 2 + 1] = toX
		points[count * 2 + 2] = toY
		x, y = toX, toY
	end

	local function quadratic(x1: number, y1: number, toX: number, toY: number)
		cubic(x + (x1 - x) * 2 / 3, y + (y1 - y) * 2 / 3, toX + (x1 - toX) * 2 / 3, toY + (y1 - toY) * 2 / 3, toX, toY)
	end

	-- https://www.w3.org/TR/SVG2/implnote.html#ArcImplementationNotes
	local function arc(rx: number, ry: number, turn: number, large: boolean, sweep: boolean, toX: number, toY: number)
		rx, ry = math.abs(rx), math.abs(ry)
		if x == toX and y == toY then
			return
		end
		if rx == 0 or ry == 0 then
			line(toX, toY)
			return
		end
		local cos, sin = math.cos(math.rad(turn)), math.sin(math.rad(turn))
		local halfX, halfY = (x - toX) / 2, (y - toY) / 2
		local ownX, ownY = cos * halfX + sin * halfY, cos * halfY - sin * halfX
		local stretch = (ownX / rx) ^ 2 + (ownY / ry) ^ 2
		if stretch > 1 then
			rx *= math.sqrt(stretch)
			ry *= math.sqrt(stretch)
		end
		local part = (rx * ownY) ^ 2 + (ry * ownX) ^ 2
		local reach = math.sqrt(math.max(0, (rx * ry) ^ 2 / part - 1))
		if large == sweep then
			reach = -reach
		end
		local middleX, middleY = reach * rx * ownY / ry, -reach * ry * ownX / rx
		local centerX = cos * middleX - sin * middleY + (x + toX) / 2
		local centerY = sin * middleX + cos * middleY + (y + toY) / 2
		local from = math.atan2((ownY - middleY) / ry, (ownX - middleX) / rx)
		local round = math.atan2((-ownY - middleY) / ry, (-ownX - middleX) / rx) - from
		if sweep and round < 0 then
			round += 2 * math.pi
		elseif not sweep and round > 0 then
			round -= 2 * math.pi
		end
		-- Round in one go, as what lies between two quarters is no corner.
		local largest = math.max(rx, ry)
		local most = 2 * math.acos(math.clamp(1 - tolerance / largest, 0, 1))
		local steps = math.clamp(math.ceil(math.abs(round) / math.max(most, 1e-3)), 2, MOST_STEPS)
		begin()
		local count = #points // 2
		for step = 1, steps - 1 do
			local angle = from + round * step / steps
			local alongX, alongY = rx * math.cos(angle), ry * math.sin(angle)
			count += 1
			points[count * 2 - 1] = centerX + cos * alongX - sin * alongY
			points[count * 2] = centerY + sin * alongX + cos * alongY
			smooth[count] = true
		end
		points[count * 2 + 1] = toX
		points[count * 2 + 2] = toY
		x, y = toX, toY
	end

	local at = 1
	local command = ""
	local given: { number } = {}
	local done = 0
	while true do
		done += 1
		if done % COMMANDS_A_REST == 0 then
			rest()
		end
		local next = string.find(d, "[^%s,]", at)
		if not next then
			break
		end
		local letter = string.match(d, "^%a", next)
		if letter then
			if not ARGUMENTS[string.upper(letter)] then
				fail(d, next, `"{letter}" is no command`)
			end
			command = letter
			at = next + 1
		elseif command == "" or ARGUMENTS[string.upper(command)] == 0 then
			fail(d, next, "a command is missing")
		end
		local upper = string.upper(command)
		if before == "" and upper ~= "M" then
			fail(d, next, "a path begins with an M, which is missing")
		end
		for index = 1, ARGUMENTS[upper] do
			local value: number?
			local start = at
			if upper == "A" and (index == 4 or index == 5) then
				value, at = flagAt(d, at)
			else
				value, at = numberAt(d, at)
			end
			if not value then
				fail(d, start, "a number is missing")
			end
			given[index] = value :: number
		end
		local isRelative = command ~= upper
		local offX, offY = if isRelative then x else 0, if isRelative then y else 0
		local a, b, c, e, f, g = given[1], given[2], given[3], given[4], given[5], given[6]
		if upper == "M" then
			contour = nil
			x, y = a + offX, b + offY
			begin()
			-- More places after the first are lines.
			command = if isRelative then "l" else "L"
		elseif upper == "L" then
			line(a + offX, b + offY)
		elseif upper == "H" then
			line(a + offX, y)
		elseif upper == "V" then
			line(x, a + offY)
		elseif upper == "C" then
			handleX, handleY = c + offX, e + offY
			cubic(a + offX, b + offY, handleX, handleY, f + offX, g + offY)
		elseif upper == "S" then
			local isAfter = before == "C" or before == "S"
			local firstX, firstY = if isAfter then 2 * x - handleX else x, if isAfter then 2 * y - handleY else y
			handleX, handleY = a + offX, b + offY
			cubic(firstX, firstY, handleX, handleY, c + offX, e + offY)
		elseif upper == "Q" then
			handleX, handleY = a + offX, b + offY
			quadratic(handleX, handleY, c + offX, e + offY)
		elseif upper == "T" then
			local isAfter = before == "Q" or before == "T"
			handleX, handleY = if isAfter then 2 * x - handleX else x, if isAfter then 2 * y - handleY else y
			quadratic(handleX, handleY, a + offX, b + offY)
		elseif upper == "A" then
			arc(a, b, c, e == 1, f == 1, g + offX, given[7] + offY)
		elseif contour then
			contour.closed = true
			contour = nil
			x, y = startX, startY
		end
		before = upper
	end
	return contours
end

return { read = read }
