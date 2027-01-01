--!strict
-- Has pictures drawn without holding up a frame: at once while there's time in it, and otherwise by Actors, or a bit each
-- frame where those can't run.
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")

local draw = require("./draw")
local settings = require("./settings")
local types = require("./types")

export type Job = {
	drawing: types.Drawing,
	look: types.Look,
	size: Vector2,
	plain: boolean,
	--- Hears the pixels, or nothing when there's a mistake in the drawing.
	done: (pixels: buffer?) -> (),
	isCancelled: boolean,
}

type Worker = { actor: Actor, job: Job? }

local SMALL_PIXELS = 16384

local queue: { Job } = {}
--- The ones that have started.
local workers: { Worker } = {}
local made = 0
local isListening = false
--- What's being drawn here, a bit each frame.
local own: { job: Job, thread: thread }? = nil
--- Seconds of this frame, up to when it was last taken up.
local spent, begun = 0, 0

local function isOverBudget(): boolean
	return spent >= settings.budget / 1000
end

local function rest()
	if spent + os.clock() - begun > settings.budget / 1000 then
		coroutine.yield()
	end
end

--[=[ Goes on with it until it's done, which this says, or the frame has no time left. ]=]
local function goOn(thread: thread, job: Job): (boolean, boolean, any)
	begun = os.clock()
	local worked, result = coroutine.resume(thread, job.drawing, job.look, job.size.X, job.size.Y, job.plain, rest)
	spent += os.clock() - begun
	return coroutine.status(thread) == "dead", worked, result
end

local function finish(job: Job, worked: boolean, result: any)
	if job.isCancelled then
		return
	end
	if not worked then
		-- Whoever asked for it has gone on, so it's told of here.
		task.spawn(error, result, 0)
	end
	job.done(if worked then result else nil)
end

local function nextJob(): Job?
	while #queue > 0 do
		local job = table.remove(queue, 1) :: Job
		if not job.isCancelled then
			return job
		end
	end
	return nil
end

local function handOut(worker: Worker)
	local job = nextJob()
	worker.job = job
	if job then
		local size = job.size
		worker.actor:SendMessage("draw", job.drawing, job.look, size.X, size.Y, job.plain, settings.budget)
	end
end

local function startWorkers()
	local player = Players.LocalPlayer
	local home = player and player:FindFirstChildOfClass("PlayerScripts")
	-- No script of a game runs while it's being made.
	if not home or not RunService:IsRunning() then
		return
	end
	while made < settings.workers do
		made += 1
		local worker: Worker = { actor = Instance.new("Actor"), job = nil }
		worker.actor.Name = "luau-svg"
		local copy = (script.Parent :: any).worker:Clone()
		local module = Instance.new("ObjectValue")
		module.Name = "Draw"
		module.Value = (script.Parent :: any).draw
		module.Parent = copy
		local done = Instance.new("BindableEvent")
		done.Name = "Done"
		done.Event:Connect(function(worked: boolean?, result: any)
			local job = worker.job
			if job then
				finish(job, worked == true, result)
			else
				table.insert(workers, worker)
			end
			handOut(worker)
		end)
		done.Parent = copy
		copy.Parent = worker.actor
		worker.actor.Parent = home
	end
end

local function step()
	spent = 0
	while not isOverBudget() do
		if not own then
			local job = if #workers == 0 then nextJob() else nil
			if not job then
				return
			end
			own = { job = job, thread = coroutine.create(draw.draw) }
		end
		local now = own :: { job: Job, thread: thread }
		if now.job.isCancelled then
			coroutine.close(now.thread)
			own = nil
			continue
		end
		local isDone, worked, result = goOn(now.thread, now.job)
		if not isDone then
			return
		end
		own = nil
		finish(now.job, worked, result)
	end
end

--[=[
	The pixels of a drawing when there's time for it in this frame, and otherwise the job that `done` will hear of. A
	mistake in the drawing is an error here, or later in the output.
]=]
local function start(
	drawing: types.Drawing,
	look: types.Look,
	size: Vector2,
	plain: boolean,
	done: (pixels: buffer?) -> ()
): (buffer?, Job?)
	if not isListening then
		isListening = true
		RunService.Heartbeat:Connect(step)
	end
	local job: Job = { drawing = drawing, look = look, size = size, plain = plain, done = done, isCancelled = false }
	local isQuiet = not own and (#queue == 0 or #workers > 0)
	local isSmall = #workers == 0 or size.X * size.Y <= SMALL_PIXELS or settings.budget == math.huge
	if isQuiet and isSmall and not isOverBudget() then
		local thread = coroutine.create(draw.draw)
		local isDone, worked, result = goOn(thread, job)
		if not worked then
			error(result, 0)
		elseif isDone then
			return result, nil
		end
		own = { job = job, thread = thread }
		startWorkers()
		return nil, job
	end
	table.insert(queue, job)
	startWorkers()
	for _, worker in workers do
		if not worker.job then
			handOut(worker)
		end
	end
	return nil, job
end

return { start = start }
