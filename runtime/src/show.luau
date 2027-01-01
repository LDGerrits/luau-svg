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
--- Seconds. A device without room for images has none until something gives it back.
local PREPARES_FOR = 10
--- As large as Roblox lets an image be.
local LARGEST = 1024

local function rounded(size: number): number
	local wanted = math.max(size, 1) * settings.density
	local step = if wanted <= 128 then 8 elseif wanted <= 512 then 16 else 32
	return math.min(math.ceil(wanted / step) * step, LARGEST)
end

--- With the room for an outline, and how much that is on both sides together.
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

--- Each label that shows something. Weak, as its place has the label in it.
local places: { [Instance]: Place } = setmetatable({}, { __mode = "kv" }) :: any

--- A picture on its way to a label.
type Coming = {
	isDropped: boolean,
	--- While the label gets it. Whoever hears of that may change or destroy the label right then.
	isPlacing: boolean,
	tint: Color3?,
	release: () -> (),
}

local function placeIn(label: ImageLabel | ImageButton): Place
	local drawing: Drawing, size: number?, slice: Rect?
	local how: Look, plain: boolean
	--- Until the label has it.
	local tint: Color3?
	--- How long the picture is that it has, or that's coming.
	local length = 0
	--- Whether the label has yet to hear of this drawing and look.
	local isNew = true
	local isOver = false
	local hasChanged = false
	local coming: Coming? = nil
	--- Lets go of the picture that the label shows.
	local letGo = nothing

	local function drop()
		if coming then
			coming.isDropped = true
			tint = tint or coming.tint
			coming.release()
			coming = nil
		end
	end

	local function update()
		local isEmpty = isNew and not (drawing.width > 0 and drawing.height > 0)
		local wide, high, room = extent(drawing, how.outline)
		local asked: number
		if size then
			asked = size
		elseif slice then
			asked = math.max(wide, high)
		else
			local space = label.AbsoluteSize
			asked = math.min(space.X / drawing.width, space.Y / drawing.height)
				* math.max(drawing.width, drawing.height)
		end
		if not isEmpty and not (asked > 0 and asked < math.huge) then
			length = 0
			return
		end
		local wanted = if isEmpty then 0 else rounded(asked)
		-- One that shrinks keeps its picture for a while, as most grow back.
		if not isNew and wanted <= length and wanted > length / 2 then
			return
		end
		-- One that isn't there yet comes first, or a label that changes each frame would show nothing.
		if coming and (coming.isPlacing or not isEmpty and not pictures.isThere(drawing, keyOf(how, wanted))) then
			hasChanged = true
			return
		end
		drop()
		isNew, hasChanged, length = false, false, wanted
		if isEmpty then
			letGo()
			letGo = nothing
			label.ImageContent = Content.none
			return
		end

		local newCenter = if slice then centerOf(slice, room / 2, wanted / math.max(wide, high)) else nil
		local isReleased, release = false, nothing
		local mine: Coming = { isDropped = false, isPlacing = false, tint = tint, release = nothing }
		tint = nil
		function mine.release()
			isReleased = true
			release()
		end
		coming = mine
		local picture: Content? = nil
		local isAsked, isThere = false, false
		local function arrive()
			if mine.isDropped then
				return
			elseif picture then
				mine.isPlacing = true
				label.ImageContent = picture
				label.ImageRectOffset = Vector2.zero
				label.ImageRectSize = Vector2.zero
				if newCenter then
					label.ScaleType = Enum.ScaleType.Slice
					label.SliceCenter = newCenter
					label.SliceScale = asked / wanted
				else
					label.ScaleType = Enum.ScaleType.Fit
				end
				if mine.tint then
					label.ImageColor3 = mine.tint
				end
				if mine.isDropped then
					return
				end
				isThere = true
				letGo()
				letGo = mine.release
			else
				tint = tint or mine.tint
			end
			coming = nil
			if hasChanged then
				update()
			end
		end
		release = hold(drawing, how, plain, wanted, function(content: Content?)
			picture = content
			if isThere then
				if content and not isReleased then
					label.ImageContent = content
				end
			elseif not isAsked then
				isAsked = true
				local isNewImage = content and content.Object and content.Object ~= label.ImageContent.Object
				if content and isNewImage and letGo ~= nothing then
					task.spawn(warm, content, arrive)
				else
					arrive()
				end
			end
		end)
		if isReleased then
			release()
		end
	end

	local place = {} :: Place
	--- What was given out last. Whoever still has an earlier one changes nothing with it.
	local latest: Shown?
	local resized = label:GetPropertyChangedSignal("AbsoluteSize"):Connect(update)
	local destroying: RBXScriptConnection
	function place.empty()
		if isOver then
			return
		end
		isOver = true
		resized:Disconnect()
		destroying:Disconnect()
		places[label] = nil
		drop()
		letGo()
		label.ImageContent = Content.none
	end
	function place.show(first: Drawing, firstLook: Look?, firstSize: number?): Shown
		local shown = {} :: Shown
		function shown:set(other: Drawing, look: Look?, otherSize: number?)
			if isOver or latest ~= shown then
				return
			end
			local mistake = mistakes.inDrawing(other) or mistakes.inLook(look) or mistakes.inSize(otherSize)
			if mistake then
				error(mistake, 2)
			end
			local newHow, newPlain, newTint = settle(other, look or {})
			drawing, size, slice = other, otherSize, look and look.slice
			how, plain, tint = newHow, newPlain, newTint
			isNew = true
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
			latest = before
			if not before then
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
		local release = nothing
		left += 1
		release = hold(drawing, how, plain, rounded(size), function(content: Content?)
			if not isThere then
				isThere = true
				left -= 1
			end
			-- Only a fixed picture is kept while nothing shows it.
			if not (content and content.Object) then
				task.defer(function()
					release()
				end)
			end
		end)
	end
	local till = os.clock() + PREPARES_FOR
	while left > 0 and os.clock() < till do
		task.wait()
	end
end

return { show = show, prepareAsync = prepareAsync }
