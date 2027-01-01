--!strict
local draw = require("./draw")
local mistakes = require("./mistakes")
local pictures = require("./pictures")
local settings = require("./settings")
local types = require("./types")
local warm = require("./warm")

type Drawing = types.Drawing
type Look = types.Look

export type Shown = {
	--- Shows another drawing, or the same with another look.
	set: (self: Shown, drawing: Drawing, look: Look?, size: number?) -> (),
	--- Gives back its room, and leaves the label empty. Destroying the label does this too.
	destroy: (self: Shown) -> (),
}

local WHITE = Color3.new(1, 1, 1)
--- A device without room for images has none until something gives it back.
local PREPARE_SECONDS = 10
--- As large as Roblox lets an image be.
local LARGEST = 1024

local function rounded(size: number): number
	local wanted = math.max(size, 1) * settings.density
	local step = if wanted <= 128 then 8 elseif wanted <= 512 then 16 else 32
	return math.min(math.ceil(wanted / step) * step, LARGEST)
end

local function extent(drawing: Drawing, outline: types.Outline?): (number, number, number)
	local room = if outline then outline.width * 2 else 0
	return drawing.width + room, drawing.height + room, room
end

local function settle(drawing: Drawing, look: Look): (Look, boolean, Color3)
	local colors = if look.colors and next(look.colors) ~= nil then look.colors else nil
	local share = draw.ownShare(drawing.shapes)
	local outline = if look.outline and look.outline.width > 0 then look.outline else nil
	local plain = share == "all" and not colors and not outline
	local how: Look = {
		color = if plain or share == "none" then nil else look.color,
		colors = colors,
		strokeWidth = look.strokeWidth,
		outline = outline,
	}
	return how, plain, if plain then look.color or WHITE else WHITE
end

local function keyOf(look: Look, size: number): string
	local parts = { tostring(size), if look.color then look.color:ToHex() else "", tostring(look.strokeWidth) }
	if look.outline then
		table.insert(parts, `{look.outline.color:ToHex()} {look.outline.width}`)
	end
	if look.colors then
		local named = {}
		for id, color in look.colors do
			table.insert(named, `{id}={color:ToHex()}`)
		end
		table.sort(named)
		table.insert(parts, table.concat(named, ","))
	end
	return table.concat(parts, "|")
end

local function hold(drawing: Drawing, how: Look, plain: boolean, length: number, hear: pictures.Hear): () -> ()
	local wide, high = extent(drawing, how.outline)
	local each = length / math.max(wide, high)
	local size = Vector2.new(math.max(1, math.round(wide * each)), math.max(1, math.round(high * each)))
	return pictures.hold(drawing, how, plain, size, keyOf(how, length), hear)
end

local function centerOf(slice: Rect, margin: number, each: number): Rect
	local function inPixels(corner: Vector2): Vector2
		return ((corner + Vector2.one * margin) * each + Vector2.one / 2):Floor()
	end
	return Rect.new(inPixels(slice.Min), inPixels(slice.Max))
end

local function nothing() end

type Place = {
	show: (drawing: Drawing, look: Look?, size: number?) -> Shown,
	empty: () -> (),
}

local places: { [Instance]: Place } = setmetatable({}, { __mode = "kv" }) :: any

type Wanted = {
	drawing: Drawing,
	how: Look,
	plain: boolean,
	tint: Color3,
	size: number?,
	slice: Rect?,
}

type Held = {
	state: "drawing" | "warming" | "placing" | "shown" | "released",
	content: Content?,
	release: () -> (),
}

local function release(held: Held?)
	if held then
		held.state = "released"
		held.release()
	end
end

local function lengthIn(label: ImageLabel | ImageButton, wanted: Wanted): number
	local drawing = wanted.drawing
	if wanted.size then
		return wanted.size
	elseif wanted.slice then
		local wide, high = extent(drawing, wanted.how.outline)
		return math.max(wide, high)
	end
	local space = label.AbsoluteSize
	return math.min(space.X / drawing.width, space.Y / drawing.height) * math.max(drawing.width, drawing.height)
end

local function put(label: ImageLabel | ImageButton, content: Content, wanted: Wanted, asked: number, length: number)
	label.ImageContent = content
	label.ImageRectOffset = Vector2.zero
	label.ImageRectSize = Vector2.zero
	if wanted.slice then
		local wide, high, room = extent(wanted.drawing, wanted.how.outline)
		label.ScaleType = Enum.ScaleType.Slice
		label.SliceCenter = centerOf(wanted.slice, room / 2, length / math.max(wide, high))
		label.SliceScale = asked / length
	else
		label.ScaleType = Enum.ScaleType.Fit
	end
end

local function placeIn(label: ImageLabel | ImageButton): Place
	local wanted: Wanted
	local begun: { wanted: Wanted, length: number }? = nil
	local tinted: Wanted? = nil
	local coming: Held? = nil
	local current: Held? = nil

	local update: () -> ()

	local function begin(asked: number, length: number)
		local goal = wanted
		local mine: Held = { state = "drawing", content = nil, release = nothing }
		coming = mine
		local function arrive()
			if mine.state == "released" then
				return
			end
			if mine.content then
				mine.state = "placing"
				put(label, mine.content, goal, asked, length)
				if tinted ~= goal then
					tinted = goal
					label.ImageColor3 = goal.tint
				end
				if mine.state == "released" then
					return
				end
				mine.state = "shown"
				release(current)
				current = mine
			else
				release(mine)
			end
			coming = nil
			update()
		end
		mine.release = hold(goal.drawing, goal.how, goal.plain, length, function(content: Content?)
			mine.content = content
			if mine.state == "shown" then
				if content then
					label.ImageContent = content
				end
			elseif mine.state == "drawing" then
				local isNewImage = content and content.Object and content.Object ~= label.ImageContent.Object
				if content and isNewImage and current then
					mine.state = "warming"
					task.spawn(warm, content, arrive)
				else
					arrive()
				end
			end
		end)
		if mine.state == "released" then
			mine.release()
		end
	end

	function update()
		local drawing = wanted.drawing
		local before = if begun and begun.wanted == wanted then begun else nil
		if not (drawing.width > 0 and drawing.height > 0) then
			if before or coming and coming.state == "placing" then
				return
			end
			begun = { wanted = wanted, length = 0 }
			release(coming)
			release(current)
			coming, current = nil, nil
			label.ImageContent = Content.none
			return
		end
		local asked = lengthIn(label, wanted)
		if not (asked > 0 and asked < math.huge) then
			begun = nil
			return
		end
		local length = rounded(asked)
		if before and length <= before.length and length > before.length / 2 then
			return
		end
		if coming and (coming.state == "placing" or not pictures.isThere(drawing, keyOf(wanted.how, length))) then
			return
		end
		release(coming)
		begun = { wanted = wanted, length = length }
		begin(asked, length)
	end

	local place = {} :: Place
	local latest: Shown?
	local resized = label:GetPropertyChangedSignal("AbsoluteSize"):Connect(update)
	local destroying: RBXScriptConnection
	function place.empty()
		if not latest then
			return
		end
		latest = nil
		resized:Disconnect()
		destroying:Disconnect()
		places[label] = nil
		release(coming)
		release(current)
		coming, current = nil, nil
		label.ImageContent = Content.none
	end
	function place.show(first: Drawing, firstLook: Look?, firstSize: number?): Shown
		local shown = {} :: Shown
		function shown:set(other: Drawing, look: Look?, size: number?)
			if latest ~= shown then
				return
			end
			local mistake = mistakes.inDrawing(other) or mistakes.inLook(look) or mistakes.inSize(size)
			if mistake then
				error(mistake, 2)
			end
			local how, plain, tint = settle(other, look or {})
			wanted = {
				drawing = other,
				how = how,
				plain = plain,
				tint = tint,
				size = size,
				slice = look and look.slice,
			}
			update()
		end
		function shown:destroy()
			if latest == shown then
				place.empty()
			end
		end
		local before = latest
		latest = shown
		local worked, mistake = pcall(shown.set, shown, first, firstLook, firstSize)
		if not worked then
			if before then
				latest = before
			else
				place.empty()
			end
			error(mistake, 0)
		end
		return shown
	end
	destroying = label.Destroying:Connect(function()
		place.empty()
	end)
	places[label] = place
	return place
end

--[=[
	Shows a drawing in a label or a button, and keeps it sharp when that changes its size. It takes the place of what was
	shown there before, which stays until this one is ready.

	With a `size`, which is how many pixels long the picture is in the layout, it doesn't go by the size of the label. That's
	for a label that something scales, as it would be drawn again and again while it grows.
]=]
local function show(label: ImageLabel | ImageButton, drawing: Drawing, look: Look?, size: number?): Shown
	local mistake = mistakes.inLabel(label)
		or mistakes.inDrawing(drawing)
		or mistakes.inLook(look)
		or mistakes.inSize(size)
	if mistake then
		error(mistake, 2)
	end
	local place = places[label] or placeIn(label)
	return place.show(drawing, look, size)
end

--[=[
	Draws pictures before they're needed, such as while the game loads, and waits until they're there. Give it some drawings
	or a whole module of them, with the size and the look that they'll be shown with. After ten seconds it goes on without
	what isn't there yet, and that still comes.
]=]
local function prepareAsync(drawings: {}, size: number, look: Look?)
	local all = drawings :: { [any]: Drawing }
	local mistake = mistakes.inLook(look) or mistakes.inSize(size or "nil")
	if type(all.shapes) == "table" and type(all.width) == "number" then
		mistake = "luau-svg: prepareAsync takes a list of drawings, so put this one in { }"
	end
	for name, drawing in if mistake then {} else all do
		mistake = mistakes.inDrawing(drawing)
		if mistake then
			mistake ..= `. It's about {name}`
			break
		end
	end
	if mistake then
		error(mistake, 2)
	end
	local left = 0
	for _, drawing in all do
		if not (drawing.width > 0 and drawing.height > 0) then
			continue
		end
		local how, plain = settle(drawing, look or {})
		local isThere = false
		local letGo = nothing
		left += 1
		letGo = hold(drawing, how, plain, rounded(size), function(content: Content?)
			if not isThere then
				isThere = true
				left -= 1
			end
			local canChange = content ~= nil and content.Object ~= nil
			if not canChange then
				task.defer(function()
					letGo()
				end)
			end
		end)
	end
	local till = os.clock() + PREPARE_SECONDS
	while left > 0 and os.clock() < till do
		task.wait()
	end
end

return { show = show, prepareAsync = prepareAsync }
