--!strict
-- Paths for what's awkward to write by hand.

local function place(x: number, y: number): string
	return string.format("%.4f %.4f", x, y)
end

local function circle(x: number, y: number, radius: number): string
	local around = string.format("A%.4f %.4f 0 1 1 ", radius, radius)
	return `M{place(x - radius, y)}{around}{place(x + radius, y)}{around}{place(x - radius, y)}Z`
end

local function rect(x: number, y: number, width: number, height: number, radius: number?): string
	local round = math.clamp(radius or 0, 0, math.min(width, height) / 2)
	local right, bottom = x + width, y + height
	if round == 0 then
		return `M{place(x, y)}L{place(right, y)}L{place(right, bottom)}L{place(x, bottom)}Z`
	end
	local corner = string.format("A%.4f %.4f 0 0 1 ", round, round)
	return `M{place(x + round, y)}L{place(right - round, y)}{corner}{place(right, y + round)}`
		.. `L{place(right, bottom - round)}{corner}{place(right - round, bottom)}`
		.. `L{place(x + round, bottom)}{corner}{place(x, bottom - round)}`
		.. `L{place(x, y + round)}{corner}{place(x + round, y)}Z`
end

--[=[ Part of a circle, clockwise from one angle to another. They're degrees, and 0 is at the top. ]=]
local function arc(x: number, y: number, radius: number, from: number, to: number): string
	local turn = math.clamp(to - from, 0, 360)
	local function at(angle: number): string
		return place(x + radius * math.sin(math.rad(angle)), y - radius * math.cos(math.rad(angle)))
	end
	local start, finish = at(from), at(from + turn)
	local around = string.format("A%.4f %.4f 0 0 1 ", radius, radius)
	if turn <= 180 then
		return `M{start}{around}{finish}`
	elseif start == finish then
		return circle(x, y, radius)
	end
	-- In two, as ends that nearly meet don't say where the middle of the circle is.
	return `M{start}{around}{at(from + turn / 2)}{around}{finish}`
end

--[=[ A slice of a circle, with the same angles as an arc. ]=]
local function pie(x: number, y: number, radius: number, from: number, to: number): string
	local edge = arc(x, y, radius, from, to)
	return if string.sub(edge, -1) == "Z" then edge else `{edge}L{place(x, y)}Z`
end

return { circle = circle, rect = rect, arc = arc, pie = pie }
