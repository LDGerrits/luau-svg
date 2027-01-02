local fs = require("@lune/fs")
local process = require("@lune/process")
local roblox = require("@lune/roblox")
local load = require("./load")

local source = "runtime/src"
local draw = load(`{source}/draw.luau`)
local mistakes = load(`{source}/mistakes.luau`)
local path = load(`{source}/path.luau`)
local paths = load(`{source}/paths.luau`)

local Color3, Vector2 = roblox.Color3, roblox.Vector2
local RED, GREEN, BLUE = Color3.new(1, 0, 0), Color3.new(0, 1, 0), Color3.new(0, 0, 1)

local function pictureOf(shapes, look, size, plain)
	local long = size or 48
	local pixels = draw.draw({ width = 24, height = 24, shapes = shapes }, look or {}, long, long, plain or false)
	local picture = {}
	function picture.parts(column, row)
		local all = {}
		for part = 0, 3 do
			all[part + 1] = buffer.readu8(pixels, (row * long + column) * 4 + part)
		end
		return all
	end
	function picture.at(x, y)
		return table.concat(picture.parts(math.floor(x / 24 * long), math.floor(y / 24 * long)), " ")
	end
	function picture.area()
		local sum = 0
		for at = 3, buffer.len(pixels) - 1, 4 do
			sum += buffer.readu8(pixels, at) / 255
		end
		return sum * (24 / long) ^ 2
	end
	return picture
end

local BLUES = {
	type = "linear",
	x1 = 0,
	y1 = 0,
	x2 = 24,
	y2 = 0,
	stops = { { offset = 0, stopColor = BLUE }, { offset = 1, stopColor = Color3.new(0, 0.5, 1) } },
}

local function below(x)
	local part = 1 / (1 + 0.2316419 * math.abs(x))
	local curve = math.exp(-x * x / 2) / math.sqrt(2 * math.pi)
	local sum = ((((1.330274429 * part - 1.821255978) * part + 1.781477937) * part - 0.356563782) * part + 0.319381530)
	local rest = curve * sum * part
	return if x > 0 then 1 - rest else rest
end

local function same(got, wanted)
	if got ~= wanted then
		error(`got {got}, and not {wanted}`, 2)
	end
end

local function near(got, wanted, off)
	if math.abs(got - wanted) > off then
		error(`got {got}, and not about {wanted}`, 2)
	end
end

local function fails(run, wanted)
	local worked, message = pcall(run)
	if worked or not string.find(tostring(message), wanted, 1, true) then
		error(`got "{message}", and not an error with "{wanted}"`, 2)
	end
end

local function filled(d, more)
	local shape = { d = d, fill = RED }
	for name, value in more or {} do
		shape[name] = value
	end
	return pictureOf({ shape }).area()
end

local function lined(d, more)
	local shape = { d = d, stroke = RED, strokeWidth = 2 }
	for name, value in more or {} do
		shape[name] = value
	end
	return pictureOf({ shape }).area()
end

local tests = {
	["every command of a path draws the same square"] = function()
		for _, d in
			{
				"M4 4L14 4L14 14L4 14Z",
				"M4 4 14 4 14 14 4 14",
				"m4,4h10v10h-10z",
				"M4 4H14V14H4z",
				"M4 4C6 4 14 4 14 4S14 12 14 14Q4 14 4 14T4 4",
				"M4 4l1e1 0l0 10l-10 0z",
				"M4 4l10 0 0 10-10 0",
			}
		do
			near(filled(d), 100, 0.3)
		end
	end,
	["numbers need nothing between them"] = function()
		near(filled("M4.5.5h10v10h-10z"), 100, 0.3)
		near(filled("M2 12a10 10 0 1120 0a10 10 0 11-20 0"), math.pi * 100, 1)
		near(filled("M2 12a10 10 0 01 20 0a10 10 0 01-20 0"), math.pi * 100, 1)
	end,
	["an arc too small for where it goes grows"] = function()
		near(filled("M2 12A1 1 0 0 1 22 12Z"), math.pi * 50, 1)
	end,
	["a mistake in a path says where it is"] = function()
		fails(function()
			path.read("M4 4L10", 0.1)
		end, 'a number is missing at character 8 of the path "M4 4L10"')
		fails(function()
			path.read("L4 4", 0.1)
		end, "a path begins with an M")
		fails(function()
			path.read("M4 4X3", 0.1)
		end, '"X" is no command')
		fails(function()
			path.read("M4 4L5 5Z 6", 0.1)
		end, "a command is missing")
	end,
	["numbers may be written in every way that SVG has"] = function()
		local function firstOf(d)
			return table.concat(path.read(d, 0.1)[1].points, " ")
		end
		same(firstOf("M1.5.25-3+4L1e1,2.5E-1"), "1.5 0.25 -3 4 10 0.25")
		same(firstOf("\n M\t-.5 , 007. l 1 1e0\r\n"), "-0.5 7 0.5 8")
		same(firstOf("M0.1 123456.789"), "0.1 123456.789")
		for _, d in { "M4 .", "M4 -", "M4 +.", "M4", "M4 4L,", "M4 4A1 1 0 2 0 5 5" } do
			fails(function()
				path.read(d, 0.1)
			end, "a number is missing")
		end
		fails(function()
			path.read("M4 4em", 0.1)
		end, '"e" is no command')
		fails(function()
			path.read("M4 4#", 0.1)
		end, "a number is missing")
		-- The flags of an arc need nothing between them.
		same(#path.read("M4 4a1 1 0 015 5", 0.1)[1].points, #path.read("M4 4a1 1 0 0 1 5 5", 0.1)[1].points)
	end,
	["a path may be empty"] = function()
		same(filled(""), 0)
	end,
	["a hole is a hole, by either rule"] = function()
		local around, within = "M2 2H22V22H2Z", "M7 7H17V17H7Z"
		near(filled(around .. within), 400, 0.5)
		near(filled(around .. within, { fillRule = "evenodd" }), 300, 0.5)
		near(filled(around .. "M7 7V17H17V7Z"), 300, 0.5)
	end,
	["what lies outside is cut off"] = function()
		near(filled("M-50 -50H50V50H-50Z"), 576, 0.01)
		near(filled("M-12 12L12 -12L36 12L12 36Z"), 576, 0.01)
		near(filled("M12 12H90V90H12Z"), 144, 0.01)
		same(filled("M-9 -9H-2V-2H-9Z"), 0)
		same(filled("M30 2H40V12H30Z"), 0)
	end,
	["a line has its width, ends and corners"] = function()
		near(lined("M4 12H20"), 32, 0.1)
		near(lined("M4 12H20", { strokeLinecap = "square" }), 36, 0.1)
		near(lined("M4 12H20", { strokeLinecap = "round" }), 32 + math.pi, 0.2)
		near(lined("M4 4H20V20H4Z"), 18 ^ 2 - 14 ^ 2, 0.3)
		near(lined("M4 4H20V20H4Z", { strokeLinejoin = "bevel" }), 18 ^ 2 - 14 ^ 2 - 2, 0.3)
		near(lined("M4 4H20V20H4Z", { strokeLinejoin = "round" }), 18 ^ 2 - 14 ^ 2 - 4 + math.pi, 0.3)
		near(lined("M4 4H20V20H4Z", { strokeMiterlimit = 1 }), 18 ^ 2 - 14 ^ 2 - 2, 0.3)
	end,
	["a line that turns tighter than it's wide stays whole"] = function()
		near(lined(paths.circle(12, 12, 2), { strokeWidth = 8 }), math.pi * 36, 0.8)
		near(lined("M12 4V20V4", { strokeLinejoin = "round" }), 32 + math.pi / 2, 0.3)
	end,
	["a line without length is a dot, if its ends are more than flat"] = function()
		near(lined("M12 12h0", { strokeLinecap = "round", strokeWidth = 4 }), math.pi * 4, 0.3)
		near(lined("M12 12z", { strokeLinecap = "square", strokeWidth = 4 }), 16, 0.3)
		same(lined("M12 12h0"), 0)
		same(lined("M12 12", { strokeLinecap = "round" }), 0)
	end,
	["a curved line ends square to the curve"] = function()
		local function arcs(...)
			local shapes = {}
			for index, ends in { ... } do
				shapes[index] = { d = paths.arc(12, 12, 8, ends[1], ends[2]), stroke = RED, strokeWidth = 6 }
			end
			return pictureOf(shapes, nil, 192)
		end
		local parts = arcs({ 0, 120 }, { 120, 240 }, { 240, 360 })
		local halves = {
			d = paths.circle(12, 12, 8),
			stroke = RED,
			strokeWidth = 6,
			strokeDasharray = { 2 * math.pi, 2 * math.pi },
		}
		local other = table.clone(halves)
		other.strokeDashoffset = 2 * math.pi
		for name, picture in { parts = parts, dashes = pictureOf({ halves, other }, nil, 192) } do
			for turn = 0, 359 do
				local x, y = 12 + 10.5 * math.sin(math.rad(turn)), 12 - 10.5 * math.cos(math.rad(turn))
				local alpha = picture.parts(math.floor(x * 8), math.floor(y * 8))[4]
				assert(alpha > 120, `{name} are open at {turn} degrees: {alpha}`)
			end
		end
	end,
	["a long path, line or outline can be drawn in many goes"] = function()
		local corners = { "M12 2" }
		for turn = 1, 2000 do
			local away = 8 + turn * 7 % 10 / 5
			local angle = math.rad(turn * 360 / 2000)
			table.insert(corners, `L{12 + away * math.sin(angle)} {12 - away * math.cos(angle)}`)
		end
		local coast = { d = table.concat(corners), fill = RED, stroke = BLUE, strokeWidth = 0.1 }
		local rests = 0
		draw.draw(
			{ width = 24, height = 24, shapes = { coast } },
			{ outline = { color = GREEN, width = 1 } },
			8,
			8,
			false,
			function()
				rests += 1
			end
		)
		assert(rests > 200, `only {rests}`)
	end,
	["a drawing says what's wrong with it"] = function()
		local function line(more)
			local shape = { d = "M0 0H9", stroke = RED }
			for name, value in more do
				shape[name] = value
			end
			return shape
		end
		local function gradient(more)
			local paint =
				{ type = "linear", x1 = 0, y1 = 0, x2 = 9, y2 = 0, stops = { { offset = 0, stopColor = RED } } }
			for name, value in more do
				paint[name] = value
			end
			return { d = "M0 0H9V9Z", fill = paint }
		end
		for wanted, shape in
			{
				["has no d"] = { fill = RED },
				['"butt", "round" or "square", and not "Round"'] = line({ strokeLinecap = "Round" }),
				['not "arcs"'] = line({ strokeLinejoin = "arcs" }),
				['not "none"'] = line({ fill = "none" }),
				["has no strokeLineCap. It's called strokeLinecap"] = line({ strokeLineCap = "round" }),
				["has no stroke-width. It's called strokeWidth"] = line({ ["stroke-width"] = 2 }),
				["a shape has no path, only d, fill,"] = { path = "M0 0H9" },
				["a group has no fill"] = { shapes = { line({}) }, fill = RED },
				["a shadow has no inner"] = { shapes = { line({}) }, shadows = { { color = RED, inner = true } } },
				["a shape has no cap"] = { shapes = { line({}) }, mask = { line({ cap = "round" }) } },
				['"pad", "reflect" or "repeat"'] = gradient({ spreadMethod = "mirror" }),
				["the type of a gradient"] = gradient({ type = "conic" }),
				["a linear gradient has no cx"] = gradient({ cx = 3 }),
				["has no color"] = gradient({ stops = { { offset = 0, color = RED } } }),
				["has no stops"] = { d = "M0 0H9V9Z", fill = { type = "radial", cx = 0, cy = 0, r = 9 } },
				["are tables"] = "M0 0H9",
			}
		do
			local mistake = mistakes.inDrawing({ width = 24, height = 24, shapes = { shape } })
			assert(mistake and string.find(mistake, wanted, 1, true), `{wanted}: {mistake}`)
		end
		local whole = gradient({ spreadMethod = "repeat", colorInterpolation = "linearRGB" })
		local group = { shapes = { whole, line({}) }, shadows = { { color = RED } }, mask = { whole } }
		same(mistakes.inDrawing({ width = 24, height = 24, shapes = { group } }), nil)
	end,
	["both files with types name the same fields and words, and a drawing may have just those"] = function()
		local function inOrder(text, pattern)
			local all = {}
			for word in string.gmatch(text, pattern) do
				table.insert(all, word)
			end
			table.sort(all)
			return table.concat(all, " ")
		end
		local function typesIn(file, record, field)
			local text, all = string.gsub(fs.readFile(`{source}/{file}`), "\r", ""), {}
			for name, over, body in string.gmatch(text, record) do
				local fields = table.clone(all[string.match(over, "extends (%w+)")] or {})
				for line in string.gmatch(body, "[^\n]+") do
					local key, kind = string.match(line, field)
					if key and kind ~= "nil" then
						kind = string.match(text, `type {string.match(kind, "^%w+")} = ("[^\n]+)`) or kind
						fields[key] = inOrder(kind, '"(%a+)"')
					end
				end
				all[name] = fields
			end
			return all
		end
		local function listed(fields)
			local all = {}
			for name, words in fields do
				table.insert(all, `{name}({words})`)
			end
			table.sort(all)
			return table.concat(all, " ")
		end
		local luau = typesIn("types.luau", "type (%w+)() = {\n(.-)\n}", "^\t(%w+): (.-)%??,$")
		local typescript = typesIn("index.d.ts", "interface (%w+)([^{\n]*){\n(.-)\n}", "^\treadonly (%w+)%??: (.+);")
		for _, name in { "Shape", "Group", "Shadow", "LinearGradient", "RadialGradient", "Stop", "Look", "Outline" } do
			same(listed(typescript[name]), listed(luau[name]))
		end

		local function gradient(kind)
			return function(more)
				more.type, more.stops = kind, {}
				return { d = "", fill = more }
			end
		end
		for name, nodeWith in
			{
				Shape = function(more)
					return more
				end,
				Group = function(more)
					more.shapes = {}
					return more
				end,
				Shadow = function(more)
					return { shapes = {}, shadows = { more } }
				end,
				LinearGradient = gradient("linear"),
				RadialGradient = gradient("radial"),
				Stop = function(more)
					return { d = "", fill = { type = "linear", stops = { more } } }
				end,
			}
		do
			local function allowed(field, pattern)
				local drawing = { width = 9, height = 9, shapes = { nodeWith({ [field] = "wrong" }) } }
				return inOrder(string.match(mistakes.inDrawing(drawing), pattern), "%f[%w]%w+")
			end
			local fields = {}
			for field, words in luau[name] do
				table.insert(fields, field)
				if words ~= "" and field ~= "type" then
					same(allowed(field, ' is (".+), and not '), inOrder(words .. " or", "%a+"))
				end
			end
			table.insert(fields, "and")
			same(allowed("none", ", only (.+)$"), inOrder(table.concat(fields, " "), "%w+"))
		end
	end,
	["dashes leave gaps"] = function()
		near(lined("M2 12H22", { strokeDasharray = { 3, 2 } }), 24, 0.2)
		near(lined("M2 12H22", { strokeDasharray = { 3, 2 }, strokeDashoffset = 3 }), 24, 0.2)
		near(lined("M2 12H22", { strokeDasharray = { 5 } }), 20, 0.2)
		near(lined("M2 12H20", { strokeDasharray = { 0, 4 }, strokeLinecap = "round" }), 5 * math.pi, 0.5)
		near(lined("M2 12H22", { strokeDasharray = { 0, 0 } }), 40, 0.2)
	end,
	["dashes round a shape meet where it began"] = function()
		local square = "M4 4H20V20H4Z"
		near(lined(square, { strokeDasharray = { 8, 8 }, strokeDashoffset = 4 }), 64, 0.3)
	end,
	["a transform moves the shape, its line and its gradient"] = function()
		near(lined("M1 1H11", { transform = { 2, 0, 0, 1, 0, 0 } }), 40, 0.2)
		near(filled("M0 0H10V10H0Z", { transform = { 0, 2, -1, 0, 12, 2 } }), 200, 0.5)
		local picture = pictureOf({
			{
				d = "M0 0H1V1H0Z",
				transform = { 24, 0, 0, 24, 0, 0 },
				fill = {
					type = "linear",
					x1 = 0,
					y1 = 0,
					x2 = 1,
					y2 = 0,
					stops = { { offset = 0.5, stopColor = RED }, { offset = 0.5, stopColor = BLUE } },
				},
			},
		})
		same(picture.at(3, 12), "255 0 0 255")
		same(picture.at(21, 12), "0 0 255 255")
	end,
	["one that goes nowhere draws nothing"] = function()
		same(filled("M0 0H10V10H0Z", { transform = { 0, 0, 0, 0, 5, 5 } }), 0)
	end,
	["a gradient goes on past its ends as it says"] = function()
		local function at(spread, x)
			local stops = {
				{ offset = 0, stopColor = RED },
				{ offset = 0.5, stopColor = RED },
				{ offset = 0.5, stopColor = BLUE },
				{ offset = 1, stopColor = BLUE },
			}
			local fill = { type = "linear", x1 = 8, y1 = 0, x2 = 16, y2 = 0, stops = stops, spreadMethod = spread }
			return pictureOf({ { d = "M0 0H24V24H0Z", fill = fill } }).at(x, 12)
		end
		local red, blue = "255 0 0 255", "0 0 255 255"
		same(at("pad", 2), red)
		same(at("pad", 22), blue)
		same(at("repeat", 2), red)
		same(at("repeat", 6), blue)
		same(at("repeat", 18), red)
		same(at("reflect", 2), blue)
		same(at("reflect", 6), red)
		same(at("reflect", 18), blue)
		same(at("reflect", 22), red)
	end,
	["a round gradient goes from its focus to its edge"] = function()
		local stops = { { offset = 0.5, stopColor = RED }, { offset = 0.5, stopColor = BLUE } }
		local picture = pictureOf({
			{
				d = "M0 0H24V24H0Z",
				fill = { type = "radial", cx = 12, cy = 12, r = 10, fx = 6, fy = 12, stops = stops },
			},
		})
		same(picture.at(6, 12), "255 0 0 255")
		same(picture.at(2.5, 12), "0 0 255 255")
		same(picture.at(12, 12), "255 0 0 255")
		same(picture.at(16, 12), "0 0 255 255")
	end,
	["a gradient without length is its last colour"] = function()
		local stops = { { offset = 0, stopColor = RED }, { offset = 1, stopColor = BLUE } }
		local fill = { type = "linear", x1 = 5, y1 = 5, x2 = 5, y2 = 5, stops = stops }
		same(pictureOf({ { d = "M0 0H24V24H0Z", fill = fill } }).at(12, 12), "0 0 255 255")
	end,
	["a group is see-through as a whole"] = function()
		local one, other = { d = "M0 0H16V24H0Z", fill = RED }, { d = "M8 0H24V24H8Z", fill = BLUE }
		local picture = pictureOf({ { shapes = { one, other }, opacity = 0.5 } })
		same(picture.at(4, 12), "255 0 0 128")
		same(picture.at(12, 12), "0 0 255 128")
	end,
	["a mask shows where it is, or where it's bright"] = function()
		local all = { { d = "M0 0H24V24H0Z", fill = RED } }
		local mask = { { d = "M0 0H12V24H0Z", fill = BLUE } }
		same(pictureOf({ { shapes = all, mask = mask } }).at(6, 12), "255 0 0 255")
		near(pictureOf({ { shapes = all, mask = mask } }).area(), 288, 0.01)
		same(pictureOf({ { shapes = all, mask = mask, maskType = "luminance" } }).at(6, 12), "255 0 0 18")
		same(pictureOf({ { shapes = all, mask = {} } }).area(), 0)
	end,
	["a look gives it its colours"] = function()
		local shapes = {
			{ d = "M0 0H12V24H0Z", fill = "currentColor" },
			{ d = "M12 0H24V24H12Z", fill = RED, id = "right" },
		}
		same(pictureOf(shapes, { color = GREEN }).at(6, 12), "0 255 0 255")
		same(pictureOf(shapes, { colors = { right = BLUE } }).at(18, 12), "0 0 255 255")
		same(pictureOf(shapes, { color = GREEN }, 48, true).at(6, 12), "255 255 255 255")
	end,
	["a look gives lines their width"] = function()
		near(pictureOf({ { d = "M4 12H20", stroke = RED } }, { strokeWidth = 3 }).area(), 48, 0.2)
	end,
	["an outline goes round all of it, in room of its own"] = function()
		local picture = pictureOf(
			{ { d = "M0 0H24V24H0Z", fill = RED } },
			{ outline = { color = BLUE, width = 3 } },
			60
		)
		same(picture.at(1, 12), "0 0 255 255")
		same(picture.at(12, 12), "255 0 0 255")
		local dot = pictureOf(
			{ { d = paths.circle(12, 12, 6), fill = RED } },
			{ outline = { color = BLUE, width = 3 } },
			120
		)
		near(dot.area() * (30 / 24) ^ 2, math.pi * 81, 3)
	end,
	["what shows nothing has the colour beside it"] = function()
		same(pictureOf({ { d = "M12 0H24V24H12Z", fill = RED } }).at(11.9, 12), "255 0 0 0")
	end,
	["how much of a drawing has the colour it's given"] = function()
		local own, other = { d = "", fill = "currentColor" }, { d = "", stroke = RED }
		local function fade(...)
			local stops = {}
			for index, color in { ... } do
				stops[index] = { offset = index - 1, stopColor = color }
			end
			return { d = "", fill = { type = "linear", x1 = 0, y1 = 0, x2 = 1, y2 = 0, stops = stops } }
		end
		same(draw.ownShare({ own, { shapes = { own } } }), "all")
		same(draw.ownShare({ own, other }), "some")
		same(draw.ownShare({ { shapes = { own, other } } }), "some")
		same(draw.ownShare({ other }), "none")
		same(draw.ownShare({ fade("currentColor", "currentColor") }), "all")
		same(draw.ownShare({ fade("currentColor", RED) }), "some")
		same(draw.ownShare({ { shapes = { own }, mask = { other } } }), "all")
		same(draw.ownShare({ { shapes = { own }, mask = { other }, maskType = "luminance" } }), "all")
		same(draw.ownShare({ { shapes = { own }, mask = { own }, maskType = "luminance" } }), "some")
		same(draw.ownShare({ { shapes = { other }, mask = { own }, maskType = "luminance" } }), "some")
		local inside = { shapes = { other }, mask = { own }, maskType = "luminance" }
		same(draw.ownShare({ { shapes = { own }, mask = { inside } } }), "some")
		same(draw.ownShare({ { shapes = { own }, shadows = { { color = "currentColor" } } } }), "all")
		same(draw.ownShare({ { shapes = { own }, shadows = { { color = BLUE } } } }), "some")
		same(draw.ownShare({ { shapes = { own }, shadows = { { color = BLUE } }, shadowOnly = true } }), "none")
	end,
	["among several colours, what shows nothing has the one beside it"] = function()
		for _, size in { 24, 33, 64, 70 } do
			local picture = pictureOf({
				{ d = "M8 8H16V16H8Z", fill = RED },
				{ d = "M0 20H24V24H0Z", fill = BLUE },
			}, nil, size)
			local function pixel(x, y)
				return picture.at((x + 0.5) * 24 / size, (y + 0.5) * 24 / size)
			end
			local from, to, half = math.floor(size / 3), math.ceil(size * 2 / 3), size // 2
			same(pixel(from - 1, half), "255 0 0 0")
			same(pixel(to, half), "255 0 0 0")
			same(pixel(half, from - 1), "255 0 0 0")
			same(pixel(half, to), "255 0 0 0")
			same(pixel(half, math.floor(size * 20 / 24) - 1), "0 0 255 0")
			same(pixel(size - 1, math.floor(size * 20 / 24) - 1), "0 0 255 0")
		end
	end,
	["what a mask leaves gets an outline of its own, in its holes too"] = function()
		local all = { { d = "M0 0H24V24H0Z", fill = RED } }
		local look = { outline = { width = 1, color = BLUE } }
		local picture = pictureOf({
			{ shapes = all, mask = { { d = "M6 6H18V18H6ZM10 10V14H14V10Z", fill = RED } } },
		}, look, 260)
		local function at(x, y)
			return picture.at((x + 1) * 24 / 26, (y + 1) * 24 / 26)
		end
		same(at(8, 12), "255 0 0 255")
		same(at(5.5, 12), "0 0 255 255")
		same(at(10.5, 12), "0 0 255 255")
		same(at(12, 12), "0 0 255 0")
		same(at(4.5, 12), "0 0 255 0")
		local outside = 14 * 14 - (4 - math.pi)
		near(picture.area() * (26 / 24) ^ 2, outside - 2 * 2, 0.5)
	end,
	["what can't be seen beside a shape has its colour, also where a gradient shows nothing"] = function()
		local paint = {
			type = "linear",
			x1 = 0,
			y1 = 0,
			x2 = 24,
			y2 = 0,
			stops = {
				{ offset = 0, stopColor = RED, stopOpacity = 0 },
				{ offset = 0.5, stopColor = RED, stopOpacity = 0 },
				{ offset = 0.5, stopColor = BLUE },
			},
		}
		local picture = pictureOf({ { d = "M0 0H24V24H0Z", fill = paint } }, {}, 24)
		same(picture.at(12, 12), "0 0 255 255")
		same(picture.at(11, 12), "0 0 255 0")
		local square = { { d = "M8 8H16V16H8Z", fill = RED }, { d = "M0 0H2V2H0Z", fill = BLUE } }
		same(pictureOf(square, { outline = { width = 0, color = GREEN } }, 24).at(7, 12), "255 0 0 0")
	end,
	["a group can't show more than all of itself"] = function()
		local all = { { d = "M0 0H24V24H0Z", fill = RED } }
		local picture = pictureOf({ { shapes = all, mask = all, opacity = 1.5 } }, {}, 24)
		same(picture.at(12, 12), "255 0 0 255")
	end,
	["an outline may be far thinner than a pixel round what a mask leaves too"] = function()
		local half = {
			shapes = { { d = "M0 0H24V24H0Z", fill = RED } },
			mask = { { d = "M0 0H12V24H0Z", fill = RED } },
		}
		for _, width in { 0.001, 0.05, 0.1, 0.5 } do
			near(pictureOf({ half }, { outline = { width = width, color = BLUE } }).area(), 12 * 24, 15)
		end
	end,
	["a shape or a group that can't be seen has no outline either"] = function()
		local look = { outline = { width = 1, color = BLUE } }
		same(pictureOf({ { d = "M8 8H16V16H8Z", fill = RED, opacity = 0 } }, look).area(), 0)
		same(pictureOf({ { shapes = { { d = "M8 8H16V16H8Z", fill = RED } }, opacity = 0 } }, look).area(), 0)
	end,
	["the helpers' paths are what they say"] = function()
		near(filled(paths.circle(12, 12, 8)), math.pi * 64, 1)
		near(filled(paths.rect(4, 4, 16, 10)), 160, 0.3)
		near(filled(paths.rect(4, 4, 16, 10, 3)), 160 - 36 + math.pi * 9, 0.5)
		near(filled(paths.pie(12, 12, 8, 0, 90)), math.pi * 16, 0.5)
		near(filled(paths.pie(12, 12, 8, 0, 270)), math.pi * 48, 1)
		near(filled(paths.pie(12, 12, 8, 0, 400)), math.pi * 64, 1)
		near(lined(paths.arc(12, 12, 8, 90, 180)), math.pi * 8, 0.5)
		same(lined(paths.arc(12, 12, 8, 30, 30)), 0)
		for _, short in { 1e-13, 1e-6, 1e-4, 1e-3, 0.01, 0.1 } do
			for _, from in { 0, 45, 100 } do
				near(filled(paths.pie(12, 12, 8, from, from + 360 - short)), math.pi * 64, 1)
				near(lined(paths.arc(12, 12, 8, from, from + 360 - short)), math.pi * 32, 1)
			end
		end
		local picture = pictureOf({ { d = paths.pie(12, 12, 8, 0, 90), fill = RED } })
		same(picture.at(15, 9), "255 0 0 255")
		same(picture.at(9, 9), "255 0 0 0")
	end,
	["a blur is a Gaussian one, however wide it is and whatever lies beside the picture"] = function()
		for _, size in { 24, 96, 200 } do
			for _, deviation in { 0.1, 0.5, 1, 2, 5, 12 } do
				for name, fill in { one = RED, several = BLUES } do
					local half = { d = "M-99 -99H12V99H-99Z", fill = fill }
					local picture = pictureOf({ { shapes = { half }, blur = deviation } }, nil, size)
					for at = 0, size - 1 do
						local from = ((at + 0.5) * 24 / size - 12) / deviation
						local alpha = picture.parts(at, size // 2)[4]
						if math.abs(from * deviation) > 24 / size then
							near(alpha, 255 * (1 - below(from)), 4)
						end
					end
					near(picture.parts(0, 0)[4], picture.parts(0, size // 2)[4], 1)
				end
			end
		end
	end,
	["a blur mixes colours by how much there is of each"] = function()
		local halves = { { d = "M0 0H12V24H0Z", fill = RED }, { d = "M12 0H24V24H12Z", fill = BLUE, opacity = 0.5 } }
		local red, _, blue, alpha = table.unpack(pictureOf({ { shapes = halves, blur = 3 } }).parts(24, 24))
		near(red, 170, 8)
		near(blue, 85, 8)
		near(alpha, 191, 4)
	end,
	["a shadow lies behind the shapes, where it's moved to"] = function()
		local square = { d = "M4 4H12V12H4Z", fill = RED }
		local picture =
			pictureOf({ { shapes = { square }, shadows = { { color = BLUE, x = 6, y = 2, opacity = 0.5 } } } })
		same(picture.at(11, 11), "255 0 0 255")
		same(picture.at(17, 13), "0 0 255 128")
		near(picture.area(), 64 + (64 - 12) * 0.5, 0.3)
		local alone = pictureOf({ { shapes = { square }, shadows = { { color = BLUE, x = 6 } }, shadowOnly = true } })
		same(alone.at(6, 8), "0 0 255 0")
		near(alone.area(), 64, 0.01)
		local turned = { 0, 1, -1, 0, 24, 0 }
		local both = pictureOf({ { shapes = { square }, shadows = { { color = BLUE, x = 4 } }, transform = turned } })
		same(both.at(16, 14), "0 0 255 255")
		near(both.area(), 8 * 12, 0.01)
	end,
	["a shadow can move by less than a pixel"] = function()
		local square = { d = "M4 4H12V12H4Z", fill = RED }
		local picture = pictureOf({
			{ shapes = { square }, shadows = { { color = BLUE, x = 0.25 } }, shadowOnly = true },
		}, nil, 24)
		same(picture.parts(4, 8)[4], 191)
		same(picture.parts(12, 8)[4], 64)
	end,
	["a shadow inside covers the shapes where they aren't under themselves"] = function()
		local square = { d = "M4 4H20V20H4Z", fill = RED }
		local picture = pictureOf({ { shapes = { square }, shadows = { { color = BLUE, x = 4, inset = true } } } })
		same(picture.at(6, 12), "0 0 255 255")
		same(picture.at(10, 12), "255 0 0 255")
		near(picture.area(), 256, 0.01)
	end,
	["what's see-through casts less, unless it's solid, and may hide what's behind it"] = function()
		local square = { d = "M4 4H12V12H4Z", fill = RED, opacity = 0.2 }
		local function at(x, more)
			more.color, more.x = BLUE, 4
			return pictureOf({ { shapes = { square }, shadows = { more } } }).parts(x * 2, 16)[4]
		end
		near(at(14, {}), 51, 1)
		same(at(14, { solid = true }), 255)
		same(at(10, { solid = true }), 255)
		same(at(10, { solid = true, knockout = true }), 51)
		same(at(14, { solid = true, knockout = true }), 255)
	end,
	["a mask, and how opaque it is, go over the blur and the shadows"] = function()
		local square = { d = "M4 4H12V12H4Z", fill = RED }
		local picture = pictureOf({
			{
				shapes = { square },
				shadows = { { color = BLUE, x = 8 } },
				mask = { { d = "M0 0H16V8H0Z", fill = RED } },
				opacity = 0.5,
			},
		})
		same(picture.at(6, 6), "255 0 0 128")
		same(picture.at(14, 6), "0 0 255 128")
		near(picture.area(), (32 + 16) * 0.5, 0.2)
	end,
	["an outline goes round the shapes, and not round their shadows or blur"] = function()
		local look = { outline = { width = 1, color = GREEN } }
		local square = { d = "M8 8H16V16H8Z", fill = RED }
		local picture = pictureOf({ { shapes = { square }, shadows = { { color = BLUE, x = 6 } } } }, look, 260)
		same(picture.at(7.5 * 24 / 26 + 0.5, 12), "0 255 0 255")
		near(picture.area() * (26 / 24) ^ 2, 100 - (4 - math.pi) + 5 * 8, 0.5)
		local alone = { shapes = { square }, shadows = { { color = BLUE, x = 6 } }, shadowOnly = true }
		near(pictureOf({ alone }, look, 260).area() * (26 / 24) ^ 2, 64, 0.3)
	end,
	["an outline goes round what a mask leaves, and not round its shadows or blur"] = function()
		local look = { outline = { width = 1, color = GREEN } }
		local square = { d = "M8 8H16V16H8Z", fill = RED }
		local mask = { { d = "M0 0H24V24H0Z", fill = RED } }
		local shaded = { shapes = { square }, shadows = { { color = BLUE, x = 6 } }, mask = mask }
		local inside = { shapes = { shaded }, mask = mask }
		for _, group in { shaded, inside } do
			near(pictureOf({ group }, look, 260).area() * (26 / 24) ^ 2, 100 - (4 - math.pi) + 5 * 8, 0.5)
		end
	end,
	["an outline leaves what's beside the picture to cast its shadow"] = function()
		local left = { d = "M-8 8H4V16H-8Z", fill = RED }
		local mask = { { d = "M-24 0H24V24H-24Z", fill = RED } }
		local shown = { shapes = { { shapes = { left }, mask = mask } }, shadows = { { color = BLUE, x = 12 } } }
		for _, look in { {}, { outline = { width = 0.01, color = GREEN } } } do
			same(pictureOf({ shown }, look).at(6, 12), "0 0 255 255")
		end
	end,
	["a shadow comes from as far as it has to"] = function()
		local far = { d = "M-992 4H-984V12H-992Z", fill = RED }
		local picture = pictureOf({ { shapes = { far }, shadows = { { color = BLUE, x = 1000, blur = 0.5 } } } })
		same(picture.at(12, 8), "0 0 255 255")
		near(picture.area(), 64, 0.5)
	end,
	["shapes of which only the shadow shows are nothing without one"] = function()
		same(pictureOf({ { shapes = { { d = "M0 0H24V24H0Z", fill = RED } }, shadowOnly = true } }).area(), 0)
	end,
	["hard edges leave no pixel covered for a part"] = function()
		local fill = { d = paths.circle(12, 12, 8.3), fill = RED, shapeRendering = "crispEdges" }
		local line = { d = "M3 5C9 20 15 -6 21 14", stroke = RED, strokeWidth = 2.3, shapeRendering = "crispEdges" }
		for _, shape in { fill, line } do
			for _, size in { 24, 50 } do
				local picture = pictureOf({ shape }, nil, size)
				for row = 0, size - 1 do
					for column = 0, size - 1 do
						local alpha = picture.parts(column, row)[4]
						if alpha ~= 0 and alpha ~= 255 then
							error(`{alpha} at {column} {row}`)
						end
					end
				end
			end
		end
		near(pictureOf({ fill }).area(), math.pi * 8.3 ^ 2, 1.5)
	end,
	["a pixel is in a shape with hard edges when its middle is"] = function()
		local function firstOf(from)
			local shape = { d = `M{from} 0H9V24H{from}Z`, fill = RED, shapeRendering = "crispEdges" }
			local picture = pictureOf({ shape }, nil, 24)
			for column = 0, 23 do
				if picture.parts(column, 12)[4] > 0 then
					return column
				end
			end
			return -1
		end
		same(firstOf(4.4), 4)
		same(firstOf(4.6), 5)
		same(firstOf(-3), 0)
		near(filled("M5 5H15V15H5ZM8 8V12H12V8Z", { shapeRendering = "crispEdges" }), 84, 0.01)
		near(filled("M5 5H15V15H5ZM8 8H12V12H8Z", { shapeRendering = "crispEdges", fillRule = "evenodd" }), 84, 0.01)
		near(filled("M12 12H90V90H12Z", { shapeRendering = "crispEdges" }), 144, 0.01)
	end,
	["a line with hard edges that's thinner than a pixel has no gaps, and is as much fainter"] = function()
		local shape = { d = "M0 5L24 11", stroke = RED, strokeWidth = 0.4, shapeRendering = "crispEdges" }
		local picture = pictureOf({ shape }, nil, 24)
		for column = 0, 23 do
			local most = 0
			for row = 0, 23 do
				most = math.max(most, picture.parts(column, row)[4])
			end
			same(most, 102)
		end
		local flat = {
			d = "M1 20H5",
			stroke = RED,
			strokeWidth = 0.4,
			shapeRendering = "crispEdges",
			transform = { 4, 0, 0, 0.5, 0, 0 },
		}
		near(pictureOf({ flat }, nil, 24).area(), 16 * 0.2, 0.1)
	end,
	["a gradient can go from one to the other as light does"] = function()
		local stops = { { offset = 0, stopColor = RED }, { offset = 1, stopColor = BLUE } }
		local function middle(linear)
			local fill =
				{ type = "linear", x1 = 0, y1 = 0, x2 = 24, y2 = 0, stops = stops, colorInterpolation = linear }
			return pictureOf({ { d = "M0 0H24V24H0Z", fill = fill } }, nil, 51).parts(25, 25)
		end
		near(middle("sRGB")[1], 128, 1)
		near(middle("linearRGB")[1], 188, 1)
		near(middle("linearRGB")[3], 188, 1)
	end,
	["a mask can go by how much light there is"] = function()
		local all = { { d = "M0 0H24V24H0Z", fill = RED } }
		local mask = { { d = "M0 0H24V24H0Z", fill = Color3.fromRGB(128, 128, 128) } }
		local function shown(kind)
			return pictureOf({ { shapes = all, mask = mask, maskType = kind } }).parts(9, 9)[4]
		end
		same(shown("alpha"), 255)
		same(shown("luminance"), 128)
		same(shown("linearLuminance"), 55)
	end,
	["a group can mix its shadows, its blur and its groups as light"] = function()
		local function all(color, more)
			local shape = { d = "M0 0H24V24H0Z", fill = color }
			for name, value in more or {} do
				shape[name] = value
			end
			return shape
		end
		local half = all(RED, { opacity = 0.5 })
		local function redOf(group, linear)
			group.colorInterpolationFilters = linear
			return pictureOf({ group }).parts(24, 24)[1]
		end
		for _, group in
			{
				{ shapes = { half }, shadows = { { color = BLUE, solid = true } } },
				{ shapes = { { shapes = { all(BLUE) } }, { shapes = { all(RED) }, opacity = 0.5 } } },
				{ shapes = { all(BLUE), all(RED, { d = "M0 0H12V24H0Z" }) }, blur = 3 },
			}
		do
			near(redOf(group, "sRGB"), 128, 10)
			near(redOf(group, "linearRGB"), 188, 10)
		end
		same(
			pictureOf({ all(BLUE), { shapes = { half }, colorInterpolationFilters = "linearRGB", blur = 0.1 } }).parts(
				24,
				24
			)[1],
			128
		)
		same(redOf({ shapes = { all(BLUE), half } }, true), 128)
	end,
	["any blur of any colours can be mixed as light"] = function()
		local seed = 7
		local function random(most)
			seed = (seed * 16807) % 2147483647
			return seed % most
		end
		local colors = { RED, Color3.new(1, 1, 1), Color3.fromHex("38BDF8"), Color3.new() }
		for _ = 1, 150 do
			local shapes = {}
			for index = 1, 3 do
				local x, y = random(20), random(20)
				shapes[index] = { d = `M{x} {y}h{1 + random(9)}v{1 + random(9)}H{x}Z`, fill = colors[1 + random(4)] }
			end
			pictureOf(
				{ { shapes = shapes, blur = 0.25 * (1 + random(8)), colorInterpolationFilters = "linearRGB" } },
				nil,
				96
			)
		end
	end,
	["however far a blur or a spread goes, it's drawn"] = function()
		local shapes = { { d = "M4 4H12V12H4Z", fill = RED }, { d = "M12 4H20V12H12Z", fill = BLUE } }
		near(pictureOf({ { shapes = shapes, spread = 1e6 } }).area(), 576, 0.01)
		same(pictureOf({ { shapes = shapes, spread = -1e6 } }).area(), 0)
		same(pictureOf({ { shapes = shapes, blur = Vector2.new(1e6, 0) } }).area(), 0)
		near(pictureOf({ { shapes = shapes, blur = Vector2.new(0, 1) } }).area(), 16 * 8, 0.3)
		local far = { color = BLUE, spread = Vector2.new(1e6, 0), blur = Vector2.new(0, 0.5) }
		near(pictureOf({ { shapes = shapes, shadows = { far }, shadowOnly = true } }).area(), 24 * 8, 0.3)
	end,
	["a dark colour stays the same when it's mixed as light"] = function()
		for value = 0, 255, 5 do
			local color = Color3.fromRGB(value, 255 - value, value // 3)
			local shapes = { { d = "M0 0H12V24H0Z", fill = color }, { d = "M12 0H24V24H12Z", fill = BLUE } }
			local parts =
				pictureOf({ { shapes = shapes, blur = 0.3, colorInterpolationFilters = "linearRGB" } }).parts(4, 24)
			same(table.concat(parts, " "), `{value} {255 - value} {value // 3} 255`)
		end
	end,
	["a spread goes that much further on each side, or less far"] = function()
		local square = { d = "M8 8H16V16H8Z", fill = RED }
		local function areaOf(more)
			more.shapes = { square }
			return pictureOf({ more }, nil, 24).area()
		end
		near(areaOf({ spread = 2 }), 12 * 12, 0.01)
		near(areaOf({ spread = 1.5 }), 11 * 11, 0.1)
		near(areaOf({ spread = -1 }), 6 * 6, 0.01)
		near(areaOf({ spread = -1.25 }), 5.5 * 5.5, 0.1)
		near(areaOf({ spread = Vector2.new(3, 0) }), 14 * 8, 0.01)
		near(areaOf({ spread = Vector2.new(1, -1) }), 10 * 6, 0.01)
		near(areaOf({ spread = Vector2.new(3, 0), transform = { 0, 1, -1, 0, 24, 0 } }), 14 * 8, 0.01)
		same(areaOf({ spread = -4 }), 0)
		same(areaOf({ spread = -400 }), 0)
		near(areaOf({ spread = 400 }), 576, 0.01)
		near(areaOf({ shadows = { { color = BLUE, spread = 2, x = 1 } } }), 12 * 12, 0.01)
		near(areaOf({ shadows = { { color = BLUE, spread = 2, blur = 0.5 } }, shadowOnly = true }), 144, 1)
		local inner = { color = BLUE, spread = -2, inset = true }
		local picture = pictureOf({ { shapes = { square }, shadows = { inner } } })
		same(picture.at(9, 12), "0 0 255 255")
		same(picture.at(12, 12), "255 0 0 255")
	end,
	["a wide shadow that's spread keeps its edge where it belongs"] = function()
		local half = { d = "M-99 -99H12V99H-99Z", fill = RED }
		for _, size in { 24, 96, 200 } do
			local shadow = { color = BLUE, spread = 2.3, blur = 2 }
			local picture = pictureOf({ { shapes = { half }, shadows = { shadow }, shadowOnly = true } }, nil, size)
			for at = 0, size - 1 do
				near(picture.parts(at, size // 2)[4], 255 * (1 - below(((at + 0.5) * 24 / size - 14.3) / 2)), 5)
			end
		end
	end,
	["colours that are spread keep the most of each"] = function()
		local shapes = { { d = "M0 0H12V24H0Z", fill = RED }, { d = "M12 0H24V24H12Z", fill = BLUE } }
		local picture = pictureOf({ { shapes = shapes, spread = 2 } })
		same(picture.at(8, 12), "255 0 0 255")
		same(picture.at(12, 12), "255 0 255 255")
		same(picture.at(15, 12), "0 0 255 255")
	end,
	["a blur can go further one way, whichever way the group is turned"] = function()
		local wide = { d = "M-99 8H99V16H-99Z", fill = RED }
		near(pictureOf({ { shapes = { wide }, blur = Vector2.new(3, 0) } }).area(), 24 * 8, 0.01)
		local square = { d = "M8 8H16V16H8Z", fill = RED }
		local function across(group, x, y)
			return pictureOf({ group }, nil, 96).parts(math.floor(x * 4), math.floor(y * 4))[4]
		end
		local straight = { shapes = { square }, blur = Vector2.new(2, 0.2) }
		local turn = { 0.8, 0.6, -0.6, 0.8, 12 - 12 * 0.8 + 12 * 0.6, 12 - 12 * 0.6 - 12 * 0.8 }
		local turned = { shapes = { square }, blur = Vector2.new(2, 0.2), transform = turn }
		for _, place in { { 0, 0 }, { 4, 0 }, { 5, 1 }, { -3, 2 }, { 0, 3 }, { 0, 5 } } do
			local x, y = place[1], place[2]
			near(across(turned, 12 + 0.8 * x - 0.6 * y, 12 + 0.6 * x + 0.8 * y), across(straight, 12 + x, 12 + y), 12)
		end
		near(pictureOf({ { shapes = { square }, spread = 1, transform = turn } }, nil, 96).area(), 100, 0.5)
		local mirrored = { -0.8, 0.6, 0.6, 0.8, 24 - turn[5], turn[6] }
		near(pictureOf({ { shapes = { square }, spread = 1, transform = mirrored } }, nil, 96).area(), 100, 0.5)
	end,
	["a picture may be as small as a pixel"] = function()
		same(pictureOf({ { d = "M0 0H24V24H0Z", fill = RED } }, nil, 1).at(0, 0), "255 0 0 255")
	end,
}

local names = {}
for name in tests do
	table.insert(names, name)
end
table.sort(names)
local failed = 0
for _, name in names do
	local worked, message = pcall(tests[name])
	if not worked then
		failed += 1
		print(`✗ {name}\n  {message}`)
	end
end
print(`{#names - failed} of {#names} passed`)
process.exit(if failed > 0 then 1 else 0)
