--!strict
local components = require("@self/components")
local draw = require("@self/draw")
local mistakes = require("@self/mistakes")
local paths = require("@self/paths")
local settings = require("@self/settings")
local showing = require("@self/show")
local types = require("@self/types")

export type Drawing = types.Drawing
export type Node = types.Node
export type Shape = types.Shape
export type Group = types.Group
export type Paint = types.Paint
export type LinearGradient = types.LinearGradient
export type RadialGradient = types.RadialGradient
export type Stop = types.Stop
export type Outline = types.Outline
export type Look = types.Look
export type Shown = showing.Shown

--[=[
	The pixels of a drawing, for an EditableImage of your own, such as on a part. Four bytes for each: red, green, blue and
	alpha, as `WritePixelsBuffer` takes them.
]=]
local function pixels(drawing: Drawing, size: Vector2, look: Look?): buffer
	local mistake = mistakes.inDrawing(drawing) or mistakes.inLook(look)
	if not mistake and typeof(size) ~= "Vector2" then
		mistake = "luau-svg: the size of pixels has to be a Vector2"
	end
	if mistake then
		error(mistake, 2)
	end
	return draw.draw(drawing, look or {}, size.X, size.Y, false)
end

return {
	show = showing.show,
	prepareAsync = showing.prepareAsync,
	reactComponent = components.react,
	videComponent = components.vide,
	pixels = pixels,
	paths = paths,
	settings = settings,
}
