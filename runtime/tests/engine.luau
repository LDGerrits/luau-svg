return function(Context)
	local AssetService = game:GetService("AssetService")
	local svg = require(game:GetService("ReplicatedStorage").svg)
	local gui = Instance.new("ScreenGui")
	gui.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")

	svg.settings.budget = math.huge
	local WORKERS = svg.settings.workers
	local RED, BLUE = Color3.new(1, 0, 0), Color3.new(0, 0, 1)
	local square = "M0 0H24V24H0Z"

	local function drawing(shape, width: number?)
		return { width = width or 24, height = 24, shapes = { shape } }
	end
	local function labelOf(width: number, height: number)
		local label = Instance.new("ImageLabel")
		label.Size = UDim2.fromOffset(width, height)
		label.Parent = gui
		return label
	end
	--- A new size is heard of a frame later, and what takes the place of another picture is loaded a frame ahead.
	local function settle()
		task.wait()
		task.wait()
	end
	--- Nothing reads a fixed one, so that's made into one that changes.
	local function read<T>(label, use: (image: EditableImage) -> T): T
		local content = label.ImageContent
		local image = content.Object or AssetService:CreateEditableImageAsync(content)
		local got = use(image)
		if not content.Object then
			image:Destroy()
		end
		return got
	end
	local function sizeOf(label): Vector2
		return read(label, function(image)
			return image.Size
		end)
	end
	local function middle(label): string
		return read(label, function(image)
			local pixel = image:ReadPixelsBuffer(image.Size // 2, Vector2.one)
			return `{buffer.readu8(pixel, 0)} {buffer.readu8(pixel, 1)} {buffer.readu8(pixel, 2)} {buffer.readu8(
				pixel,
				3
			)}`
		end)
	end
	local function same(got, wanted)
		if got ~= wanted then
			error(`got {got}, and not {wanted}`, 2)
		end
	end

	local function comeLater()
		local label = labelOf(100, 100)
		local shown = svg.show(label, drawing({ d = square, fill = RED }))
		same(middle(label), "0 0 0 0")
		local function colorIn(seconds: number): string
			local till = os.clock() + seconds
			local first = middle(label)
			while os.clock() < till and middle(label) == first do
				task.wait()
			end
			return middle(label)
		end
		same(colorIn(20), "255 0 0 255")
		for turn = 1, 20 do
			shown:set(drawing({ d = square, fill = if turn == 20 then BLUE else RED }))
			same(middle(label), "255 0 0 255")
		end
		while middle(label) == "255 0 0 255" do
			task.wait()
		end
		same(middle(label), "0 0 255 255")
		shown:set(drawing({ d = square, fill = RED }))
		label:Destroy()
		task.wait(1)
	end

	local function withoutActors()
		svg.settings.budget, svg.settings.workers = 0.0001, 0
	end

	local beforeActors = {
		["what's gone before it's drawn holds up nothing else"] = function()
			withoutActors()
			local gone, label = labelOf(200, 200), labelOf(4, 4)
			svg.show(gone, drawing({ d = square, fill = RED }), { outline = { width = 2, color = BLUE } })
			gone:Destroy()
			svg.show(label, drawing({ d = square, fill = BLUE }))
			local frames = 0
			while label.ImageContent == Content.none do
				task.wait()
				frames += 1
				assert(frames < 200, "it waits for the one that's gone")
			end
		end,
		["with no time left and no Actors, pictures come later"] = function()
			withoutActors()
			comeLater()
		end,
	}
	local tests = {
		["a label shows a drawing at twice its size"] = function()
			local label = labelOf(32, 32)
			svg.show(label, drawing({ d = square, fill = RED }))
			same(sizeOf(label), Vector2.new(64, 64))
			same(label.ScaleType, Enum.ScaleType.Fit)
			same(middle(label), "255 0 0 255")
		end,
		["it keeps its shape in a label of another shape"] = function()
			local label = labelOf(100, 16)
			svg.show(label, drawing({ d = square, fill = RED }, 48))
			same(sizeOf(label), Vector2.new(64, 32))
		end,
		["it's drawn again when the label grows, and not for a little less"] = function()
			local label = labelOf(32, 32)
			svg.show(label, drawing({ d = square, fill = RED }))
			label.Size = UDim2.fromOffset(64, 64)
			settle()
			same(sizeOf(label).X, 128)
			label.Size = UDim2.fromOffset(50, 50)
			settle()
			same(sizeOf(label).X, 128)
			label.Size = UDim2.fromOffset(16, 16)
			settle()
			same(sizeOf(label).X, 32)
		end,
		["with a size of its own it doesn't go by the label, which something may scale"] = function()
			local label = labelOf(32, 32)
			local scale = Instance.new("UIScale")
			scale.Scale = 0.5
			scale.Parent = label
			local red = drawing({ d = square, fill = RED })
			local shown = svg.show(label, red, nil, 32)
			local first = label.ImageContent
			same(sizeOf(label).X, 64)
			scale.Scale = 2
			settle()
			same(label.ImageContent, first)
			shown:set(red, nil, 64)
			settle()
			same(sizeOf(label).X, 128)
			shown:set(red, nil, 16)
			settle()
			same(sizeOf(label).X, 32)
			shown:set(red)
			settle()
			same(sizeOf(label).X, 128)
		end,
		["with a slice, its corners keep their size in a label of any shape"] = function()
			local label = labelOf(300, 40)
			local panel = drawing({ d = square, fill = RED })
			local shown = svg.show(label, panel, { slice = Rect.new(6, 8, 18, 16) })
			same(label.ScaleType, Enum.ScaleType.Slice)
			same(sizeOf(label), Vector2.new(48, 48))
			same(label.SliceCenter, Rect.new(12, 16, 36, 32))
			same(label.SliceScale, 0.5)
			shown:set(panel, { slice = Rect.new(6, 8, 18, 16) }, 48)
			settle()
			same(label.SliceCenter.Min * label.SliceScale, Vector2.new(12, 16))
			shown:set(panel, { slice = Rect.new(6, 8, 18, 16), outline = { width = 4, color = BLUE } })
			settle()
			same(label.SliceCenter.Min * label.SliceScale, Vector2.new(10, 12))
			shown:set(panel)
			settle()
			same(label.ScaleType, Enum.ScaleType.Fit)
		end,
		["a label without a size gets its picture once it has one"] = function()
			local label = labelOf(0, 0)
			svg.show(label, drawing({ d = square, fill = RED }))
			label.Size = UDim2.fromOffset(20, 20)
			settle()
			same(sizeOf(label).X, 40)
		end,
		["labels that show the same share one picture, in any colour"] = function()
			local plain = drawing({ d = square, fill = "currentColor" })
			local one, other = labelOf(32, 32), labelOf(32, 32)
			svg.show(one, plain, { color = RED })
			svg.show(other, plain, { color = BLUE })
			same(one.ImageContent, other.ImageContent)
			same(one.ImageColor3, RED)
			same(other.ImageColor3, BLUE)
			same(middle(one), "255 255 255 255")
		end,
		["another look of a drawing with colours is another picture"] = function()
			local flag = drawing({ d = square, fill = RED, id = "cloth" })
			local one, other = labelOf(32, 32), labelOf(32, 32)
			svg.show(one, flag)
			svg.show(other, flag, { colors = { cloth = BLUE } })
			same(middle(one), "255 0 0 255")
			same(middle(other), "0 0 255 255")
		end,
		["a label can change what it shows"] = function()
			local label = labelOf(32, 32)
			local shown = svg.show(label, drawing({ d = square, fill = RED }))
			shown:set(drawing({ d = square, fill = BLUE }))
			-- Roblox loads the next one for a frame, and the label would be empty meanwhile.
			same(middle(label), "255 0 0 255")
			settle()
			same(middle(label), "0 0 255 255")
			shown:destroy()
			same(label.ImageContent, Content.none)
			shown = svg.show(label, drawing({ d = square, fill = RED }))
			shown:set(drawing({ d = square, fill = BLUE }))
			shown:destroy()
			settle()
			same(label.ImageContent, Content.none)
		end,
		["what changes each frame is a new picture each frame"] = function()
			local label = labelOf(32, 32)
			local shown = svg.show(label, drawing({ d = square, fill = RED }))
			local changes = 0
			label:GetPropertyChangedSignal("ImageContent"):Connect(function()
				changes += 1
			end)
			for turn = 1, 20 do
				shown:set(drawing({ d = square, fill = Color3.fromRGB(turn, 0, 0) }))
				task.wait()
			end
			assert(changes >= 18, `{changes} in 20 frames`)
		end,
		["what changes all the time leaves no images behind, and is never fixed"] = function()
			local label = labelOf(100, 100)
			local shown = svg.show(label, drawing({ d = square, fill = RED }))
			local fixes = Context.Replace(AssetService, "CreateDataModelContentAsync")
			for turn = 1, 400 do
				shown:set(drawing({ d = svg.paths.pie(12, 12, 12, 0, turn), fill = BLUE }))
				if turn % 20 == 0 then
					task.wait()
				end
			end
			fixes:Restore()
			same(#fixes.Calls, 0)
			same(middle(label), "0 0 255 255")
		end,
		["a picture that stays is fixed, and is the same after"] = function()
			local label, other = labelOf(32, 32), labelOf(32, 32)
			local red = drawing({ d = square, fill = RED })
			local shown = svg.show(label, red)
			assert(label.ImageContent.Object, "it can't be there at once")
			task.wait(2)
			same(label.ImageContent.SourceType, Enum.ContentSourceType.Opaque)
			same(middle(label), "255 0 0 255")
			shown:destroy()
			red.shapes[1].d = "M"
			svg.show(other, red)
			same(middle(other), "255 0 0 255")
			label.Size = UDim2.fromOffset(64, 64)
			settle()
			same(label.ImageContent, Content.none)
		end,
		["what's prepared is there at once, and is kept until something shows it"] = function()
			local red, blue = drawing({ d = square, fill = RED }), drawing({ d = square, fill = BLUE })
			svg.settings.budget = 0.0001
			svg.prepareAsync({ one = red, other = blue, none = { width = 0, height = 0, shapes = {} } }, 32)
			task.wait(1)
			for color, prepared in { ["255 0 0 255"] = red, ["0 0 255 255"] = blue } do
				local label = labelOf(32, 32)
				svg.show(label, prepared, { color = BLUE })
				same(label.ImageContent.Object, nil)
				same(middle(label), color)
			end
			svg.prepareAsync({ red }, 32)
			svg.settings.budget = math.huge
			local wrong = drawing({ d = "M0 0L4", fill = RED })
			local after = drawing({ d = square, fill = RED })
			svg.prepareAsync({ wrong, after }, 32)
			task.wait(1)
			local label = labelOf(32, 32)
			svg.show(label, after)
			same(label.ImageContent.Object, nil)
		end,
		["preparing doesn't wait for room that never comes"] = function()
			local none = Context.Replace(AssetService, "CreateEditableImage", function()
				return nil
			end)
			local began = os.clock()
			svg.prepareAsync({ drawing({ d = square, fill = RED }) }, 32)
			assert(os.clock() - began < 15, "it waited too long")
			none:Restore()
			task.wait(3)
		end,
		["more than there's room for all come, in the order they were asked"] = function()
			local labels = {}
			for index = 1, 150 do
				labels[index] = labelOf(200, 200)
				svg.show(labels[index], drawing({ d = square, fill = Color3.fromRGB(index, 0, 7) }))
			end
			same(labels[150].ImageContent, Content.none)
			local come = 0
			for index, label in labels do
				if label.ImageContent == Content.none then
					label:GetPropertyChangedSignal("ImageContent"):Once(function()
						assert(come < index, `{index} came after {come}`)
						come = index
					end)
				end
			end
			task.wait(5)
			same(come, 150)
			for index, label in labels do
				same(middle(label), `{index} 0 7 255`)
				assert(not label.ImageContent.Object, "one isn't fixed")
			end
		end,
		["a label without room keeps what it had, and gets its picture when there is room"] = function()
			local kept = labelOf(200, 200)
			svg.show(kept, drawing({ d = square, fill = RED }))
			local full = Context.Replace(AssetService, "CreateEditableImage", function()
				return nil
			end)
			local other = labelOf(200, 200)
			svg.show(other, drawing({ d = square, fill = BLUE }))
			local gone = labelOf(200, 200)
			svg.show(gone, drawing({ d = square, fill = BLUE }))
			gone:Destroy()
			kept.Size = UDim2.fromOffset(250, 250)
			settle()
			same(other.ImageContent, Content.none)
			same(middle(kept), "255 0 0 255")
			same(sizeOf(kept).X, 400)
			full:Restore()
			task.wait(3)
			same(middle(other), "0 0 255 255")
			same(sizeOf(kept).X, 512)
		end,
		["when Roblox won't fix a picture, all still come, and it tries again later"] = function()
			local refused = Context.Replace(AssetService, "CreateDataModelContentAsync", function()
				return Enum.CreateContentResult.Unknown, Content.none
			end)
			local labels = {}
			for index = 1, 40 do
				labels[index] = labelOf(200, 200)
				svg.show(labels[index], drawing({ d = square, fill = Color3.fromRGB(index, 0, 7) }))
			end
			task.wait(3)
			for index, label in labels do
				same(middle(label), `{index} 0 7 255`)
				assert(label.ImageContent.Object, "it's fixed after all")
			end
			refused:Restore()
			task.wait(12)
			for index, label in labels do
				same(middle(label), `{index} 0 7 255`)
				assert(not label.ImageContent.Object, "one isn't fixed")
			end
		end,
		["one with a mistake that's found later leaves the label what it had, and open to another"] = function()
			svg.settings.budget = 0.0001
			local label = labelOf(32, 32)
			local shown = svg.show(label, drawing({ d = square, fill = RED }))
			task.wait(2)
			shown:set(drawing({ shapes = { { d = square, fill = BLUE }, { d = "M0 0L4", fill = BLUE } } }))
			task.wait(2)
			same(middle(label), "255 0 0 255")
			shown:set(drawing({ d = square, fill = BLUE }))
			task.wait(6)
			svg.settings.budget = math.huge
			same(middle(label), "0 0 255 255")
		end,
		["a drawing without a size shows nothing, and is no error"] = function()
			local label = labelOf(32, 32)
			local shown = svg.show(label, { width = 0, height = 0, shapes = {} })
			same(label.ImageContent, Content.none)
			shown:set(drawing({ d = square, fill = RED }))
			same(middle(label), "255 0 0 255")
			shown:set({ width = 0, height = 0, shapes = {} })
			same(label.ImageContent, Content.none)
			shown:set(drawing({ d = square, fill = BLUE }))
			same(middle(label), "0 0 255 255")
		end,
		["a drawing without a size still shows nothing when its label grows"] = function()
			local label = labelOf(32, 32)
			svg.show(label, { width = 0, height = 0, shapes = {} }, nil, 32)
			label.Size = UDim2.fromOffset(64, 64)
			settle()
			same(label.ImageContent, Content.none)
		end,
		["a component has room for an outline, and none for one that isn't there"] = function()
			local component = svg.reactComponent({
				useRef = function()
					return {}
				end,
				useLayoutEffect = function() end,
				createElement = function(_, props)
					return props
				end,
			})
			local function sizeWith(width: number)
				return component({
					drawing = drawing({ d = square, fill = RED }),
					outline = { width = width, color = BLUE },
				}).Size
			end
			same(sizeWith(2), UDim2.fromOffset(28, 28))
			same(sizeWith(0), UDim2.fromOffset(24, 24))
			same(sizeWith(-2), UDim2.fromOffset(24, 24))
		end,
		["a mistake says what's wrong, and changes nothing that's shown"] = function()
			local label = labelOf(32, 32)
			local red = drawing({ d = square, fill = RED })
			local shown = svg.show(label, red)
			local dyed = drawing({ d = square, fill = "red" })
			local tries = {
				{ "the drawing is nil", shown.set, shown, nil },
				{ 'not "red"', shown.set, shown, dyed },
				{ 'not "red"', svg.show, labelOf(32, 32), dyed },
				{ 'not "red"', svg.show, label, dyed },
				{ "a list of drawings", svg.prepareAsync, red, 24 },
				{ "about heart", svg.prepareAsync, { heart = 3 }, 24 },
				{ "has to be a Vector2", svg.pixels, red, 24 },
				{ "not in a Folder", svg.show, Instance.new("Folder"), red },
				{ "the drawing is nil", svg.show, label, nil },
				{ 'the drawing is "heart"', svg.show, label, "heart" },
				{ "this table is no drawing", svg.show, label, { red = red } },
				{ "a number, and not a table", svg.show, label, red, 24 },
				{ "has no colour", svg.show, label, red, { colour = BLUE } },
				{ "outline needs a color", svg.show, label, red, { outline = { width = 1 } } },
			} :: { { any } }
			for _, try in tries do
				local worked, problem = pcall(table.unpack(try, 2, 5))
				assert(not worked and string.find(problem, try[1], 1, true), `{try[1]}: {problem}`)
			end
			local _, problem = pcall(svg.pixels, dyed, Vector2.one)
			assert(string.find(problem, 'not "red"', 1, true), problem)
			shown:set({ width = 24, height = 24, shapes = { { d = "M0 0L4", fill = BLUE } } })
			settle()
			same(middle(label), "255 0 0 255")
			shown:set(red)
			label.Size = UDim2.fromOffset(64, 64)
			settle()
			same(sizeOf(label).X, 128)
			same(middle(label), "255 0 0 255")
		end,
		["the largest is as large as Roblox allows"] = function()
			local label = labelOf(700, 700)
			svg.show(label, drawing({ d = square, fill = RED }))
			same(sizeOf(label), Vector2.new(1024, 1024))
			same(middle(label), "255 0 0 255")
		end,
		["once destroyed, it stays so"] = function()
			local label = labelOf(32, 32)
			local first = svg.show(label, drawing({ d = square, fill = RED }))
			first:destroy()
			first:set(drawing({ d = square, fill = RED }))
			same(label.ImageContent, Content.none)
			svg.show(label, drawing({ d = square, fill = BLUE }))
			first:destroy()
			same(middle(label), "0 0 255 255")
		end,
		["showing another in the same label ends the first, which stays until the other is there"] = function()
			local label = labelOf(32, 32)
			local first = svg.show(label, drawing({ d = square, fill = RED }))
			svg.show(label, drawing({ d = square, fill = BLUE }))
			same(middle(label), "255 0 0 255")
			first:set(drawing({ d = square, fill = RED }))
			first:destroy()
			settle()
			same(middle(label), "0 0 255 255")
			label.Size = UDim2.fromOffset(64, 64)
			settle()
			same(sizeOf(label).X, 128)
			same(middle(label), "0 0 255 255")
		end,
		["a colour that the game gave it stays when it grows"] = function()
			local label = labelOf(0, 0)
			local plain = drawing({ d = square, fill = "currentColor" })
			local shown = svg.show(label, plain, { color = BLUE })
			label.Size = UDim2.fromOffset(32, 32)
			settle()
			same(label.ImageColor3, BLUE)
			label.ImageColor3 = RED
			label.Size = UDim2.fromOffset(64, 64)
			settle()
			same(sizeOf(label).X, 128)
			same(label.ImageColor3, RED)
			shown:set(plain, { color = BLUE })
			same(label.ImageColor3, BLUE)
		end,
		["with no time left, pictures come from Actors"] = function()
			svg.settings.budget, svg.settings.workers = 0.0001, 2
			comeLater()
			local home = game:GetService("Players").LocalPlayer.PlayerScripts
			assert(home:FindFirstChildOfClass("Actor"), "no Actor helps")
		end,
		["a mistake in what a label shows next keeps nothing from the others"] = function()
			svg.settings.workers = 1
			for turn = 1, 6 do
				svg.settings.budget = 0.0001
				local shared = drawing({ d = square, fill = Color3.fromRGB(turn, 0, 0) })
				local one, other = labelOf(100, 100), labelOf(100, 100)
				local shown = svg.show(one, shared)
				svg.show(other, shared)
				assert(middle(other) ~= `{turn} 0 0 255`, "it's there at once")
				shown:set(drawing({ d = "M0 0L4", fill = BLUE }))
				svg.settings.budget = math.huge
				local till = os.clock() + 20
				while other.ImageContent == Content.none and os.clock() < till do
					task.wait()
				end
				same(middle(other), `{turn} 0 0 255`)
				shown:set(drawing({ d = square, fill = BLUE }))
				settle()
				same(middle(one), "0 0 255 255")
			end
		end,
		["one that waited for room is drawn once, and isn't fixed sooner for it"] = function()
			task.wait(2)
			local fillers = {}
			for index = 1, 4 do
				fillers[index] = labelOf(512, 512)
				svg.show(fillers[index], drawing({ d = square, fill = Color3.fromRGB(index, 9, 9) }))
			end
			local label = labelOf(32, 32)
			local create, fix = AssetService.CreateEditableImage, AssetService.CreateDataModelContentAsync
			local own, made, fixed = nil, 0, 0
			local images = Context.Replace(AssetService, "CreateEditableImage", function(...)
				made += 1
				own = create(...)
				return own
			end)
			local fixes = Context.Replace(AssetService, "CreateDataModelContentAsync", function(service, content)
				if own and content.Object == own then
					fixed += 1
					return Enum.CreateContentResult.Unknown, Content.none
				end
				return fix(service, content)
			end)
			svg.show(label, drawing({ d = square, fill = BLUE }))
			same(label.ImageContent, Content.none)
			while label.ImageContent == Content.none do
				task.wait()
			end
			task.wait(0.1)
			images:Restore()
			fixes:Restore()
			same(middle(label), "0 0 255 255")
			same(made, 1)
			same(fixed, 0)
		end,
		["a label that's destroyed or changed by who hears of its picture leaves nothing behind"] = function()
			for _, how in { "destroy", "set" } do
				local label = labelOf(32, 32)
				local shown
				label:GetPropertyChangedSignal("ImageContent"):Once(function()
					if how == "destroy" then
						label:Destroy()
					elseif shown then
						shown:set(drawing({ d = square, fill = BLUE }))
					end
				end)
				shown = svg.show(label, drawing({ d = square, fill = RED }))
				settle()
				if how == "destroy" then
					same(label.ImageContent, Content.none)
				else
					same(middle(label), "0 0 255 255")
				end
			end
		end,
		["without the setting that Roblox asks for, nothing shows and nothing stops"] = function()
			local images = Context.Replace(AssetService, "CreateEditableImage", function()
				error("not allowed", 0)
			end)
			local label = labelOf(32, 32)
			local red = drawing({ d = square, fill = RED })
			local shown = svg.show(label, red)
			svg.prepareAsync({ red }, 64)
			images:Restore()
			same(label.ImageContent, Content.none)
			shown:set(red)
			same(middle(label), "255 0 0 255")
		end,
		["what's there already doesn't wait for what isn't"] = function()
			local one, other = labelOf(32, 32), labelOf(32, 32)
			local red = drawing({ d = square, fill = RED })
			svg.show(one, red)
			task.wait(1)
			svg.settings.budget, svg.settings.workers = 0, 0
			local shown = svg.show(other, drawing({ d = square, fill = BLUE }))
			same(other.ImageContent, Content.none)
			shown:set(red)
			same(middle(other), "255 0 0 255")
			svg.settings.budget = math.huge
			settle()
			same(middle(other), "255 0 0 255")
		end,
		["many at once all come, in the right places"] = function()
			svg.settings.budget = 1
			local labels = {}
			for index = 1, 60 do
				local label = labelOf(20 + index, 20 + index)
				svg.show(label, drawing({ d = square, fill = Color3.fromRGB(index, 255 - index, 7) }))
				labels[index] = label
			end
			task.wait(5)
			for index, label in labels do
				same(middle(label), `{index} {255 - index} 7 255`)
			end
			svg.settings.budget = math.huge
		end,
		["pixels fill an image of your own"] = function()
			local image = AssetService:CreateEditableImage({ Size = Vector2.new(64, 32) })
			image:WritePixelsBuffer(
				Vector2.zero,
				image.Size,
				svg.pixels(drawing({ d = square, fill = RED }, 48), image.Size)
			)
			same(buffer.readu8(image:ReadPixelsBuffer(Vector2.new(31, 31), Vector2.one), 0), 255)
		end,
		["a mistake in a path leaves nothing behind"] = function()
			local label = labelOf(32, 32)
			svg.show(label, drawing({ d = "M0 0L4", fill = RED }))
			same(label.ImageContent, Content.none)
			local shown = svg.show(label, drawing({ d = square, fill = RED }))
			same(middle(label), "255 0 0 255")
			shown:destroy()
		end,
	}

	local failed, count, isOver = 0, 0, false
	local function run(all)
		for name, test in all do
			count += 1
			local worked, message = pcall(test)
			svg.settings.budget, svg.settings.workers = math.huge, WORKERS
			if not worked then
				failed += 1
				print(`✗ {name}\n  {message}`)
			end
			gui:ClearAllChildren()
		end
	end
	task.spawn(function()
		run(beforeActors)
		run(tests)
		isOver = true
	end)
	-- Running out of time isn't a failure to r-engine, so this ends before that.
	local till = os.clock() + 150
	while not isOver and os.clock() < till do
		task.wait()
	end
	assert(isOver, "the tests took too long")
	print(`{count - failed} of {count} passed`)
	assert(failed == 0, `{failed} failed`)
	print("@done")
end
