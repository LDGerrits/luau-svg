--!strict
-- Has the device load an image before anything shows it, as what shows one that isn't loaded is empty for a frame, unless it
-- stretches it. Roblox only does that for what's really drawn: not for what's outside the screen or wholly transparent, and
-- `PreloadAsync` is too soon.
local Players = game:GetService("Players")

--- Seconds. Nothing is drawn while the game's UI is hidden.
local PATIENCE = 1
--- All but invisible, on one pixel.
local TRANSPARENCY = 0.99

local gui: ScreenGui? = nil

local function home(): ScreenGui?
	local player = Players.LocalPlayer
	local all = player and player:FindFirstChildOfClass("PlayerGui")
	-- There's none in a plugin, for one.
	if all and not (gui and gui.Parent) then
		local new = Instance.new("ScreenGui")
		new.Name = "luau-svg"
		new.ResetOnSpawn = false
		new.Parent = all
		gui = new
	end
	return if all then gui else nil
end

local function frames()
	task.wait()
	task.wait()
end

local function warm(content: Content, use: () -> ())
	local label = Instance.new("ImageLabel")
	label.BackgroundTransparency = 1
	label.ImageTransparency = TRANSPARENCY
	label.Size = UDim2.fromOffset(1, 1)
	label.ImageContent = content
	label.Parent = home()
	if content.Object then
		task.wait()
	else
		local till = os.clock() + PATIENCE
		while label.Parent and not label.IsLoaded and os.clock() < till do
			task.wait()
		end
		-- It says so a little before it's on the screen.
		frames()
	end
	task.spawn(use)
	frames()
	label:Destroy()
end

return warm
