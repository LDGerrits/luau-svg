-- The components with the real React and Vide, from Luau and from roblox-ts. Runs offline: mise run test:components
return function()
	local ReplicatedStorage = game:GetService("ReplicatedStorage")
	local packages = ReplicatedStorage.rbxts_include.node_modules["@rbxts"]
	local function package(name: string)
		local found = packages[name]
		return require(if found:IsA("ModuleScript") then found else found.src) :: any
	end
	local svg, React, ReactRoblox, Vide =
		package("luau-svg"), package("react"), package("react-roblox"), package("vide")
	svg.settings.budget = math.huge

	local gui = Instance.new("ScreenGui")
	gui.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
	local RED, BLUE = Color3.new(1, 0, 0), Color3.new(0, 0, 1)
	local flag = {
		width = 24,
		height = 12,
		shapes = {
			{ d = "M0 0H24V12H0Z", fill = "currentColor" },
			{ d = "M0 0H1V1H0Z", fill = RED, id = "cloth" },
		},
	}
	local other = { width = 24, height = 24, shapes = { { d = "M0 0H24V24H0Z", fill = RED } } }

	local function same(got, wanted)
		if got ~= wanted then
			error(`got {got}, and not {wanted}`, 2)
		end
	end
	local function settle()
		for _ = 1, 4 do
			task.wait()
		end
	end
	local function middle(label): string
		local image = label.ImageContent.Object
		local pixel = image:ReadPixelsBuffer(image.Size // 2, Vector2.one)
		return `{buffer.readu8(pixel, 0)} {buffer.readu8(pixel, 1)} {buffer.readu8(pixel, 2)}`
	end

	--- Each way to put a picture in the gui. Gives back what changes its properties, and what takes it out.
	local ways = {
		React = function(first)
			local Svg = svg.reactComponent(React)
			local root = ReactRoblox.createRoot(Instance.new("Folder"))
			local function render(props)
				root:render(ReactRoblox.createPortal({
					Picture = React.createElement(Svg, props, { Corner = React.createElement("UICorner") }),
				}, gui))
			end
			render(first)
			return render, function()
				root:unmount()
			end
		end,
		Vide = function(first)
			-- As in Luau, where it has no JSX.
			local plain = table.clone(Vide)
			plain.jsx = nil
			local Svg = svg.videComponent(plain)
			local sources = {}
			for name, value in first do
				sources[name] = Vide.source(value)
			end
			local unmount = Vide.mount(function()
				local props = table.clone(sources)
				props.Name = "Picture"
				props[1] = Vide.create("UICorner")({})
				return Svg(props)
			end, gui)
			return function(props)
				for name, value in props do
					sources[name](value)
				end
			end, unmount
		end,
	}
	for name, mount in ways do
		local change, unmount = mount({ drawing = flag, size = 48, color = BLUE, ZIndex = 3 })
		settle()
		local label = gui.Picture
		same(middle(label), "0 0 255")
		same(label.Size, UDim2.fromOffset(48, 24))
		same(label.ZIndex, 3)
		assert(label:FindFirstChildOfClass("UICorner"), "a child is missing")
		change({ drawing = flag, size = 48, color = RED, ZIndex = 4 })
		settle()
		same(gui.Picture, label)
		same(middle(label), "255 0 0")
		same(label.ZIndex, 4)
		change({ drawing = other, size = 24, color = RED, ZIndex = 4 })
		settle()
		same(middle(label), "255 0 0")
		same(label.Size, UDim2.fromOffset(24, 24))
		unmount()
		settle()
		same(label.ImageContent, Content.none)
		label:Destroy()
		local _, unmountPlain = mount({ drawing = flag })
		settle()
		label = gui.Picture
		same(label.Size, UDim2.fromOffset(24, 12))
		unmountPlain()
		settle()
		-- Or its picture stays in memory. Vide leaves the label itself where it is.
		same(label.ImageContent, Content.none)
		label:Destroy()
		print(`{name} from Luau works`)
	end

	local root = ReactRoblox.createRoot(Instance.new("Folder"))
	root:render(ReactRoblox.createPortal(require(ReplicatedStorage.out.react).picture(flag), gui))
	settle()
	assert(gui.Picture.ImageContent.Object and gui.Picture:FindFirstChildOfClass("UICorner"), "React shows nothing")
	root:unmount()
	settle()
	local blue = Vide.source(BLUE)
	local unmount = Vide.mount(function()
		return require(ReplicatedStorage.out.vide).picture(flag, blue)
	end, gui)
	settle()
	assert(gui.Picture.ImageContent.Object and gui.Picture:FindFirstChildOfClass("UICorner"), "Vide shows nothing")
	local before = gui.Picture.ImageContent
	blue(RED)
	settle()
	assert(gui.Picture.ImageContent ~= before, "Vide doesn't follow a source")
	unmount()
	same(gui.Picture.ImageContent, Content.none)
	print("both work from roblox-ts")
end
