-- Draws what the tool wrote: lune run runtime/tests/draw jobs.json, with a list of { module, width, height, out }, where
-- each module holds one drawing. Writes red, green, blue and alpha of each pixel, and prints how long all of it took.
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local process = require("@lune/process")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local load = require("./load")

local draw = load("runtime/src/draw.luau")
local took = 0
for _, job in serde.decode("json", fs.readFile(process.args[1])) do
	local module = luau.load(
		fs.readFile(job.module),
		{ debugName = job.module, environment = { Color3 = roblox.Color3, Vector2 = roblox.Vector2, table = table } }
	)()
	local _, drawing = next(module)
	local start = os.clock()
	local pixels = draw.draw(drawing, { color = roblox.Color3.new() }, job.width, job.height, false)
	took += os.clock() - start
	fs.writeFile(job.out, buffer.tostring(pixels))
end
print(took)
