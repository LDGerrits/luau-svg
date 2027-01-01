--!strict
return {
	--[=[
		Pixels drawn for each pixel that Roblox lays things out by. The screen of a phone has two or three, and Roblox
		doesn't say how many.
	]=]
	density = 2,
	--[=[
		Milliseconds that drawing may take of a frame. What doesn't fit comes a few frames later. With `math.huge`
		everything is drawn at once, however long the game stands still for it.
	]=]
	budget = 4,
	--[=[ How many Actors help when there's more to draw than fits in a frame. Each has the same `budget`. 0 for none. ]=]
	workers = 4,
}
