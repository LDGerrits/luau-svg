--!strict
local Players = game:GetService("Players")
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local TweenService = game:GetService("TweenService")

local icons = require(ReplicatedStorage.Shared.icons)
local svg = require(ReplicatedStorage.Packages.svg)

local PAPER, INK = Color3.fromHex("FFF8EC"), Color3.fromHex("43358F")

local gui = Instance.new("ScreenGui")
gui.ResetOnSpawn = false
gui.Parent = (Players.LocalPlayer :: Player):WaitForChild("PlayerGui")

local paper = Instance.new("Frame")
paper.AnchorPoint = Vector2.new(0.5, 0.5)
paper.AutomaticSize = Enum.AutomaticSize.XY
paper.BackgroundColor3 = PAPER
paper.Position = UDim2.fromScale(0.5, 0.5)
paper.Parent = gui
local corner = Instance.new("UICorner")
corner.CornerRadius = UDim.new(0, 24)
corner.Parent = paper
local padding = Instance.new("UIPadding")
padding.PaddingTop, padding.PaddingBottom = UDim.new(0, 28), UDim.new(0, 28)
padding.PaddingLeft, padding.PaddingRight = UDim.new(0, 28), UDim.new(0, 28)
padding.Parent = paper
local rows = Instance.new("UIListLayout")
rows.Padding = UDim.new(0, 24)
rows.SortOrder = Enum.SortOrder.LayoutOrder
rows.Parent = paper

local function newRow(): Frame
	local row = Instance.new("Frame")
	row.AutomaticSize = Enum.AutomaticSize.XY
	row.BackgroundTransparency = 1
	row.LayoutOrder = #paper:GetChildren()
	row.Parent = paper
	local layout = Instance.new("UIListLayout")
	layout.FillDirection = Enum.FillDirection.Horizontal
	layout.Padding = UDim.new(0, 24)
	layout.SortOrder = Enum.SortOrder.LayoutOrder
	layout.VerticalAlignment = Enum.VerticalAlignment.Center
	layout.Parent = row
	return row
end

local function newLabel(row: Frame, size: number): ImageLabel
	local label = Instance.new("ImageLabel")
	label.BackgroundTransparency = 1
	label.LayoutOrder = #row:GetChildren()
	label.Size = UDim2.fromOffset(size, size)
	label.Parent = row
	return label
end

-- While a game loads. What was drawn before is there at once.
svg.prepareAsync(icons, 72, { color = INK })

-- As they were drawn. `currentColor` is whatever you give it.
local drawn = newRow()
for _, icon in { icons.heart, icons.coin, icons.moon, icons.search, icons.settings } do
	svg.show(newLabel(drawn, 72), icon, { color = INK })
end

-- The same drawings in other looks: a line round them, thinner lines, other colours for what has an id.
local looks = newRow()
svg.show(newLabel(looks, 72), icons.heart, { outline = { color = INK, width = 1.5 } })
svg.show(newLabel(looks, 72), icons.search, { color = INK, strokeWidth = 1 })
for _, cloth in { "E5484D", "3B82F6", "F5A524" } do
	svg.show(newLabel(looks, 72), icons.flag, { colors = { cloth = Color3.fromHex(cloth) } })
end

-- One drawing for panels of any shape: only the middle of it stretches.
local panels = newRow()
for _, width in { 168, 264 } do
	local panel = newLabel(panels, 72)
	panel.Size = UDim2.fromOffset(width, 72)
	svg.show(panel, icons.panel, { color = INK, slice = Rect.new(10, 10, 22, 19) })
end

-- One that's made in code, and changes all the time.
local moving = newRow()
local ring = svg.show(newLabel(moving, 72), { width = 24, height = 24, shapes = {} })
RunService.Heartbeat:Connect(function()
	local part = os.clock() / 4 % 1
	ring:set({
		width = 24,
		height = 24,
		shapes = {
			{ d = svg.paths.circle(12, 12, 9), stroke = INK, strokeWidth = 3, opacity = 0.15 },
			{ d = svg.paths.arc(12, 12, 9, 0, part * 360), stroke = INK, strokeWidth = 3, strokeLinecap = "round" },
		},
	})
end)

-- It's drawn again when it grows, so it stays sharp.
local growing = newLabel(moving, 24)
svg.show(growing, icons.heart)
TweenService:Create(
	growing,
	TweenInfo.new(1.5, Enum.EasingStyle.Sine, Enum.EasingDirection.InOut, -1, true),
	{ Size = UDim2.fromOffset(120, 120) }
):Play()
