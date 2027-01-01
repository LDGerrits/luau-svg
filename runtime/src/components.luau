--!strict
local mistakes = require("./mistakes")
local showing = require("./show")
local types = require("./types")

--- What isn't meant for the label itself.
local OWN =
	{ drawing = true, size = true, color = true, colors = true, strokeWidth = true, outline = true, slice = true }

--- Without a size it's as large as the drawing says it is, as a picture on a page.
local function sizeFor(drawing: types.Drawing, size: number?, outline: types.Outline?): UDim2
	local mistake = mistakes.inDrawing(drawing) or mistakes.inLook({ outline = outline }) or mistakes.inSize(size)
	if mistake then
		error(mistake, 0)
	end
	if not (drawing.width > 0 and drawing.height > 0) then
		return UDim2.new()
	end
	local room = if outline then outline.width * 2 else 0
	local wide, high = drawing.width + room, drawing.height + room
	local each = if size then size / math.max(wide, high) else 1
	return UDim2.fromOffset(wide * each, high * each)
end

local function lookOf(props: { [any]: any }): types.Look
	return {
		color = props.color,
		colors = props.colors,
		strokeWidth = props.strokeWidth,
		outline = props.outline,
		slice = props.slice,
	}
end

--[=[
	A React component that shows a drawing in an ImageLabel, made with the React of the game. It takes the `drawing`, its
	`size` and what a look has, and hands everything else on to the label. Without a `size` it's as large as the drawing says,
	unless it gets a `Size`, as a panel with a `slice` does.
]=]
local function reactComponent(React: any): (props: { [any]: any }) -> any
	return function(props)
		local labelRef = React.useRef(nil)
		local shownRef = React.useRef(nil)
		React.useLayoutEffect(function()
			if shownRef.current then
				shownRef.current:set(props.drawing, lookOf(props), props.size)
			else
				shownRef.current = showing.show(labelRef.current, props.drawing, lookOf(props), props.size)
			end
		end)
		local label: { [any]: any } = { ref = labelRef, BackgroundTransparency = 1 }
		if not props.Size then
			label.Size = sizeFor(props.drawing, props.size, props.outline)
		end
		for name, value in props do
			if not OWN[name] then
				label[name] = value
			end
		end
		return React.createElement("ImageLabel", label)
	end
end

--[=[ The same for Vide. Each of its properties can be a source, and the picture then follows that. ]=]
local function videComponent(Vide: any): (props: { [any]: any }) -> ImageLabel
	-- Only the one for roblox-ts has it, for what JSX can say and `create` can't. Vide raises an error for what it lacks.
	local jsx: ((class: string, props: { [any]: any }) -> ImageLabel)? = rawget(Vide, "jsx")
	return function(props)
		local function current(): { [any]: any }
			local now = {}
			for name in OWN do
				now[name] = Vide.read(props[name])
			end
			return now
		end
		local given: { [any]: any } = { BackgroundTransparency = 1 }
		if not props.Size then
			given.Size = function()
				local now = current()
				return sizeFor(now.drawing, now.size, now.outline)
			end
		end
		for name, value in props do
			if name == "children" then
				table.insert(given, value)
			elseif not OWN[name] then
				given[name] = value
			end
		end
		local label = if jsx then jsx("ImageLabel", given) else Vide.create("ImageLabel")(given)
		local shown: showing.Shown? = nil
		Vide.effect(function()
			local now = current()
			if shown then
				shown:set(now.drawing, lookOf(now), now.size)
			else
				shown = showing.show(label, now.drawing, lookOf(now), now.size)
			end
		end)
		-- Vide only takes what's gone out of its parent.
		Vide.cleanup(function()
			if shown then
				shown:destroy()
			end
		end)
		return label
	end
end

return { react = reactComponent, vide = videComponent }
