--!strict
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
	done: (pixels: buffer?) -> (),
	isCancelled: boolean,
}

type Running = { job: Job, thread: thread }

type Result = { worked: true, pixels: buffer } | { worked: false, mistake: any }

type Worker = { actor: Actor, job: Job? }

local SMALL_PIXELS = 16384

local queue: { Job } = {}
local readyWorkers: { Worker } = {}
local made = 0
local isListening = false
local drawnHere: Running? = nil
local spent, begun = 0, 0

local function isOverBudget(): boolean
	return spent >= settings.budget / 1000
end

local function rest()
	if spent + os.clock() - begun > settings.budget / 1000 then
		coroutine.yield()
	end
end

local function resultOf(worked: boolean, returned: any): Result
	return if worked then { worked = true, pixels = returned } else { worked = false, mistake = returned }
end

local function begin(job: Job): Running
	return { job = job, thread = coroutine.create(draw.draw) }
end

local function resume(running: Running): Result?
	local job, thread = running.job, running.thread
	begun = os.clock()
	local worked, returned = coroutine.resume(thread, job.drawing, job.look, job.size.X, job.size.Y, job.plain, rest)
	spent += os.clock() - begun
	return if coroutine.status(thread) == "dead" then resultOf(worked, returned) else nil
end

local function finish(job: Job, result: Result)
	if job.isCancelled then
		return
	end
	if result.worked then
		job.done(result.pixels)
	else
		task.spawn(error, result.mistake, 0)
		job.done(nil)
	end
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
		done.Event:Connect(function(worked: boolean?, returned: any)
			local job = worker.job
			if job then
				finish(job, resultOf(worked == true, returned))
			else
				table.insert(readyWorkers, worker)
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
		if not drawnHere then
			local job = if #readyWorkers == 0 then nextJob() else nil
			if not job then
				return
			end
			drawnHere = begin(job)
		end
		local now = drawnHere :: Running
		if now.job.isCancelled then
			coroutine.close(now.thread)
			drawnHere = nil
			continue
		end
		local result = resume(now)
		if not result then
			return
		end
		drawnHere = nil
		finish(now.job, result)
	end
end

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
	local isQuiet = not drawnHere and (#queue == 0 or #readyWorkers > 0)
	local isSmall = #readyWorkers == 0 or size.X * size.Y <= SMALL_PIXELS or settings.budget == math.huge
	if isQuiet and isSmall and not isOverBudget() then
		local running = begin(job)
		local result = resume(running)
		if result then
			if not result.worked then
				error(result.mistake, 0)
			end
			return result.pixels, nil
		end
		drawnHere = running
		startWorkers()
		return nil, job
	end
	table.insert(queue, job)
	startWorkers()
	for _, worker in readyWorkers do
		if not worker.job then
			handOut(worker)
		end
	end
	return nil, job
end

return { start = start }
