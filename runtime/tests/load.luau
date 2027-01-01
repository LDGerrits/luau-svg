-- Loads a module of the runtime outside Roblox, with Roblox's own types from Lune.
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local roblox = require("@lune/roblox")

local loaded: { [string]: any } = {}

local function load(file: string): any
	if loaded[file] then
		return loaded[file]
	end
	local folder = string.match(file, "^(.*)/[^/]*$") or "."
	local environment = {
		Color3 = roblox.Color3,
		Vector2 = roblox.Vector2,
		require = function(wanted: string)
			return load(`{folder}/{string.gsub(wanted, "^%./", "")}.luau`)
		end,
	}
	local run = luau.load(
		luau.compile(fs.readFile(file), { optimizationLevel = 2, debugLevel = 1 }),
		{ debugName = file, environment = environment, codegenEnabled = true }
	)
	loaded[file] = run()
	return loaded[file]
end

return load
