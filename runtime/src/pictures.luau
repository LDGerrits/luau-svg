--!strict
-- The life of a picture: drawn into an image that can change, and fixed after a moment. Fixed content doesn't count towards
-- the little memory that Roblox has for images that can change.
local AssetService = game:GetService("AssetService")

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

type Picture = {
	drawing: types.Drawing,
	look: types.Look,
	plain: boolean,
	key: string,
	size: Vector2,
	bytes: number,
	state: "waiting" | "drawing" | "drawn" | "fixing" | "fixed" | "gone",
	hears: { [Hear]: true },
	job: schedule.Job?,
	image: EditableImage?,
	content: Content?,
}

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
	local all = pictures[picture.drawing]
	all[picture.key] = nil
	if next(all) == nil then
		pictures[picture.drawing] = nil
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

--- What goes wrong is only told of in the output. It's no mistake of whoever shows it, who may be drawing the whole UI.
local function beginIfRoom(picture: Picture): boolean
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
		picture.drawing,
		picture.look,
		picture.size,
		picture.plain,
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
		if not beginIfRoom(picture) then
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

local function hold(
	drawing: types.Drawing,
	look: types.Look,
	plain: boolean,
	size: Vector2,
	key: string,
	hear: Hear
): () -> ()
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
	local picture: Picture = {
		drawing = drawing,
		look = look,
		plain = plain,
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
	if #waiting > 0 or not beginIfRoom(picture) then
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

--[=[ Whether a picture can be shown right away. ]=]
local function isThere(drawing: types.Drawing, key: string): boolean
	local all = pictures[drawing]
	local known = all and all[key]
	return known ~= nil and known.content ~= nil
end

return { hold = hold, isThere = isThere }
