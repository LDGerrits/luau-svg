--!strict
-- Fixed content doesn't count towards the little memory that Roblox has for images that can change.
local AssetService = game:GetService("AssetService")

local draw = require("./draw")
local schedule = require("./schedule")
local types = require("./types")
local warm = require("./warm")

local FIXES_AFTER_SECONDS = 0.25
--- Well below what Roblox has room for, as the game may want some.
local LIVE_BYTES_ALLOWED = 16 * 1024 * 1024
local UNUSED_BYTES_KEPT = 64 * 1024 * 1024
local FIXES_AGAIN_AFTER_SECONDS = 10
local ASKS_AGAIN_AFTER_SECONDS = 1

export type Hear = (content: Content?) -> ()

export type Styled = { drawing: types.Drawing, look: types.Look, plain: boolean, tint: Color3 }

type Picture = {
	styled: Styled,
	key: string,
	size: Vector2,
	bytes: number,
	state: "waiting" | "drawing" | "drawn" | "fixing" | "fixed" | "gone",
	hears: { [Hear]: true },
	job: schedule.Job?,
	image: EditableImage?,
	content: Content?,
}

local WHITE = Color3.new(1, 1, 1)

local pictures: { [types.Drawing]: { [string]: Picture } } = {}
local live: { [Picture]: true } = {}
local liveBytes = 0
local waiting: { Picture } = {}
local unused: { Picture } = {}
local unusedBytes = 0
local canFix = true
local isAsking = false
local hasWarned, hasFailed = false, false

local admit: () -> ()

local function takeOut(all: { Picture }, picture: Picture)
	local at = table.find(all, picture)
	if at then
		table.remove(all, at)
	end
end

local function forget(picture: Picture)
	local all = pictures[picture.styled.drawing]
	all[picture.key] = nil
	if next(all) == nil then
		pictures[picture.styled.drawing] = nil
	end
end

local function destroyImage(picture: Picture)
	local image = picture.image
	if image then
		picture.image = nil
		image:Destroy()
		live[picture] = nil
		liveBytes -= picture.bytes
		if #waiting > 0 then
			task.defer(admit)
		end
	end
end

local function discard(picture: Picture)
	if picture.job then
		picture.job.isCancelled = true
	end
	if picture.state == "waiting" then
		takeOut(waiting, picture)
	end
	picture.state = "gone"
	forget(picture)
	destroyImage(picture)
end

local function setUnused(picture: Picture)
	table.insert(unused, picture)
	unusedBytes += picture.bytes
	while unusedBytes > UNUSED_BYTES_KEPT do
		local oldest = table.remove(unused, 1) :: Picture
		unusedBytes -= oldest.bytes
		forget(oldest)
	end
end

local function tell(picture: Picture)
	for hear in table.clone(picture.hears) do
		if picture.hears[hear] then
			task.spawn(hear, picture.content)
		end
	end
end

local fixAll: () -> ()

local function fix(picture: Picture)
	if picture.state ~= "drawn" or not canFix then
		return
	end
	picture.state = "fixing"
	task.spawn(function()
		local worked, result, content = pcall(function()
			return AssetService:CreateDataModelContentAsync(picture.content :: Content)
		end)
		if not worked or result ~= Enum.CreateContentResult.Success then
			picture.state = "drawn"
			if next(picture.hears) == nil then
				discard(picture)
			end
			if canFix then
				canFix = false
				task.delay(FIXES_AGAIN_AFTER_SECONDS, function()
					canFix = true
					fixAll()
				end)
				admit()
			end
			return
		end
		warm(content, function()
			picture.content = content
			picture.state = "fixed"
			if next(picture.hears) == nil then
				setUnused(picture)
			else
				tell(picture)
			end
		end)
		destroyImage(picture)
	end)
end

function fixAll()
	for picture in table.clone(live) do
		fix(picture)
	end
end

local function finish(picture: Picture, pixels: buffer?)
	picture.job = nil
	local image = picture.image
	if not pixels or not image then
		discard(picture)
		tell(picture)
		return
	end
	image:WritePixelsBuffer(Vector2.zero, picture.size, pixels)
	picture.content = Content.fromObject(image)
	picture.state = "drawn"
	tell(picture)
	if #waiting > 0 then
		fix(picture)
	else
		task.delay(FIXES_AFTER_SECONDS, fix, picture)
	end
end

local function beginUnlessFull(picture: Picture): boolean
	if canFix and liveBytes > 0 and liveBytes + picture.bytes > LIVE_BYTES_ALLOWED then
		return false
	end
	-- Roblox's types say that there always is one, but there's none when the device has no room left.
	local made, image = pcall(function()
		return AssetService:CreateEditableImage({ Size = picture.size }) :: EditableImage?
	end)
	if not made then
		if not hasFailed then
			hasFailed = true
			task.spawn(
				error,
				`luau-svg can't draw anything, as it can't make an EditableImage: {image}. In a published game, turn on `
					.. '"Enable Mesh / Image APIs" in its settings on the Creator Dashboard.',
				0
			)
		end
		finish(picture, nil)
		return true
	end
	if not image then
		if not hasWarned then
			hasWarned = true
			warn("luau-svg: this device has no memory left for images, so some drawings have to wait for it")
		end
		return false
	end
	picture.image = image
	picture.state = "drawing"
	live[picture] = true
	liveBytes += picture.bytes
	local worked, pixels, job = pcall(
		schedule.start,
		picture.styled.drawing,
		picture.styled.look,
		picture.size,
		picture.styled.plain,
		function(drawn: buffer?)
			finish(picture, drawn)
		end
	)
	if not worked then
		task.spawn(error, pixels, 0)
		finish(picture, nil)
	elseif pixels then
		finish(picture, pixels)
	else
		picture.job = job
	end
	return true
end

--- For when something else than a picture gives room back, which nothing tells.
local function askAgain()
	if not isAsking then
		isAsking = true
		task.delay(ASKS_AGAIN_AFTER_SECONDS, function()
			isAsking = false
			admit()
		end)
	end
end

function admit()
	while #waiting > 0 do
		local picture = table.remove(waiting, 1) :: Picture
		if not beginUnlessFull(picture) then
			table.insert(waiting, 1, picture)
			askAgain()
			return
		end
	end
end

local function letGo(picture: Picture, hear: Hear)
	if not picture.hears[hear] then
		return
	end
	picture.hears[hear] = nil
	if next(picture.hears) ~= nil then
		return
	end
	if picture.state == "fixed" then
		setUnused(picture)
	elseif picture.state ~= "fixing" and picture.state ~= "gone" then
		discard(picture)
	end
end

local function style(drawing: types.Drawing, look: types.Look): Styled
	local colors = if look.colors and next(look.colors) ~= nil then look.colors else nil
	local share = draw.ownShare(drawing.shapes)
	local outline = if look.outline and look.outline.width > 0 then look.outline else nil
	local plain = share == "all" and not colors and not outline
	return {
		drawing = drawing,
		look = {
			color = if plain or share == "none" then nil else look.color,
			colors = colors,
			strokeWidth = look.strokeWidth,
			outline = outline,
		},
		plain = plain,
		tint = if plain then look.color or WHITE else WHITE,
	}
end

local function keyOf(look: types.Look, size: number): string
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

local function hold(styled: Styled, length: number, hear: Hear): () -> ()
	local drawing, key = styled.drawing, keyOf(styled.look, length)
	local all = pictures[drawing]
	local known = all and all[key]
	if known then
		if known.state == "fixed" and next(known.hears) == nil then
			takeOut(unused, known)
			unusedBytes -= known.bytes
		end
		known.hears[hear] = true
		if known.content then
			hear(known.content)
		end
		return function()
			letGo(known, hear)
		end
	end
	local wide, high = draw.extent(drawing, styled.look.outline)
	local each = length / math.max(wide, high)
	local size = Vector2.new(math.max(1, math.round(wide * each)), math.max(1, math.round(high * each)))
	local picture: Picture = {
		styled = styled,
		key = key,
		size = size,
		bytes = size.X * size.Y * 4,
		state = "waiting",
		hears = { [hear] = true },
	}
	if not all then
		all = {}
		pictures[drawing] = all
	end
	all[key] = picture
	if #waiting > 0 or not beginUnlessFull(picture) then
		table.insert(waiting, picture)
		if #waiting == 1 then
			fixAll()
		end
		askAgain()
	end
	return function()
		letGo(picture, hear)
	end
end

local function isThere(styled: Styled, length: number): boolean
	local all = pictures[styled.drawing]
	local known = all and all[keyOf(styled.look, length)]
	return known ~= nil and known.content ~= nil
end

return { style = style, hold = hold, isThere = isThere }
