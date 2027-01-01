-- Plays an example, and looks for its pictures. Runs offline in r-engine: mise run test:examples
return function()
	local player = game:GetService("Players").LocalPlayer
	-- With a harness, r-engine starts none of the game's scripts, so this does.
	for _, scripts in game:GetService("StarterPlayer").StarterPlayerScripts:GetChildren() do
		local copy = scripts:Clone()
		for _, source in copy:GetDescendants() do
			if source:IsA("LocalScript") then
				source.Enabled = false
			end
		end
		copy.Parent = player:WaitForChild("PlayerScripts")
		for _, source in copy:GetDescendants() do
			if source:IsA("LocalScript") then
				source.Enabled = true
			end
		end
	end
	task.wait(1)
	local labels = 0
	for _, label in player:WaitForChild("PlayerGui"):GetDescendants() do
		if label:IsA("ImageLabel") then
			labels += 1
			assert(label.ImageContent ~= Content.none, `{label:GetFullName()} has no picture`)
		end
	end
	assert(labels > 0, "the example shows nothing")
	print(`{labels} pictures`)
end
