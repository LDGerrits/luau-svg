--!strict
-- Draws beside the game. `schedule` puts a copy of this in each of its Actors: where the package is, it does nothing.
local RunService = game:GetService("RunService")

local actor = script:GetActor()
local module = script:FindFirstChild("Draw")
if not actor or not module then
	return
end
-- In here before anything runs in parallel, as `require` can't.
local draw = (require :: any)((module :: ObjectValue).Value).draw
local done = (script :: any).Done :: BindableEvent

local spent, begun, budget = 0, 0, 0
RunService.Heartbeat:Connect(function()
	spent = 0
end)

local function rest()
	-- Roblox waits for its Actors before it shows a frame.
	if spent + os.clock() - begun > budget then
		task.wait()
		task.desynchronize()
		spent, begun = 0, os.clock()
	end
end

actor:BindToMessageParallel("draw", function(drawing, look, width, height, plain, milliseconds)
	budget = milliseconds / 1000
	begun = os.clock()
	local worked, result = pcall(draw, drawing, look, width, height, plain, rest)
	spent += os.clock() - begun
	task.synchronize()
	done:Fire(worked, result)
end)
done:Fire()
