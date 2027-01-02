local fs = require("@lune/fs")
local luau = require("@lune/luau")
local process = require("@lune/process")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local load = require("./load")

local draw = load("runtime/src/draw.luau")
local mistakes = load("runtime/src/mistakes.luau")
local took = 0
for _, job in serde.decode("json", fs.readFile(process.args[1])) do
	local module = luau.load(
		fs.readFile(job.module),
		{ debugName = job.module, environment = { Color3 = roblox.Color3, Vector2 = roblox.Vector2, table = table } }
	)()
	local _, drawing = next(module)
	local mistake = mistakes.inDrawing(drawing)
	if mistake then
		error(`{job.name}: the runtime takes no drawing like this. {mistake}`, 0)
	end
	local start = os.clock()
	local pixels = draw.draw(drawing, { color = roblox.Color3.new() }, job.width, job.height, false)
	took += os.clock() - start
	fs.writeFile(job.out, buffer.tostring(pixels))
end
print(took)
