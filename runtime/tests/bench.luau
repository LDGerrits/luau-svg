-- How long drawing takes, in r-engine. Without --native is how a phone runs it.
return function(Context)
	local draw = require(game:GetService("ReplicatedStorage").svg.draw)
	local hex = Color3.fromHex
	local HEART =
		"M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"
	local GEAR =
		"M12 15.5A3.5 3.5 0 0 1 8.5 12 3.5 3.5 0 0 1 12 8.5a3.5 3.5 0 0 1 3.5 3.5 3.5 3.5 0 0 1-3.5 3.5m7.43-2.53c.04-.32.07-.64.07-.97s-.03-.66-.07-1l2.11-1.63c.19-.15.24-.42.12-.64l-2-3.46c-.12-.22-.39-.31-.61-.22l-2.49 1c-.52-.39-1.06-.73-1.69-.98l-.37-2.65A.506.506 0 0 0 14 2h-4c-.25 0-.46.18-.5.42l-.37 2.65c-.63.25-1.17.59-1.69.98l-2.49-1c-.22-.09-.49 0-.61.22l-2 3.46c-.13.22-.07.49.12.64L4.57 11c-.04.34-.07.67-.07 1s.03.65.07.97l-2.11 1.66c-.19.15-.25.42-.12.64l2 3.46c.12.22.39.3.61.22l2.49-1.01c.52.4 1.06.74 1.69.99l.37 2.65c.04.24.25.42.5.42h4c.25 0 .46-.18.5-.42l.37-2.65c.63-.26 1.17-.59 1.69-.99l2.49 1.01c.22.08.49 0 .61-.22l2-3.46c.12-.22.07-.49-.12-.64z"
	local GRADIENT = {
		type = "linear",
		x1 = 0,
		y1 = 0,
		x2 = 24,
		y2 = 24,
		stops = { { offset = 0, stopColor = hex("FF7D78") }, { offset = 1, stopColor = hex("F5313F") } },
	}
	local RADIAL = {
		type = "radial",
		cx = 9,
		cy = 8,
		r = 16,
		stops = { { offset = 0, stopColor = hex("FFF3A6") }, { offset = 1, stopColor = hex("E88A12") } },
	}

	local ICONS = {
		{
			name = "check, one line",
			plain = true,
			shapes = {
				{
					d = "M20 6 9 17l-5-5",
					stroke = "currentColor",
					strokeWidth = 2,
					strokeLinecap = "round",
					strokeLinejoin = "round",
				},
			},
		},
		{ name = "gear, one shape", plain = true, shapes = { { d = GEAR, fill = "currentColor" } } },
		{
			name = "heart, in colour",
			shapes = { { d = HEART, fill = hex("F5313F") }, { d = "M6 8a2 2 0 012-2", stroke = hex("FFFFFF") } },
		},
		{ name = "heart, gradient", shapes = { { d = HEART, fill = GRADIENT } } },
		{ name = "heart, radial", shapes = { { d = HEART, fill = RADIAL } } },
		{
			name = "heart, outline",
			shapes = { { d = HEART, fill = GRADIENT } },
			look = { outline = { width = 1.5, color = hex("4A2F8F") } },
		},
		{
			name = "heart, mask",
			shapes = {
				{
					shapes = { { d = "M0 0H24V24H0Z", fill = GRADIENT } },
					mask = { { d = HEART, fill = hex("FFFFFF") } },
				},
			},
		},
		{
			name = "heart, see-through",
			shapes = { { opacity = 0.5, shapes = { { d = HEART, fill = GRADIENT } } } },
		},
		{
			name = "heart, shadow",
			shapes = {
				{
					shadows = { { color = hex("000000"), opacity = 0.4, y = 1, blur = 1 } },
					shapes = { { d = HEART, fill = GRADIENT } },
				},
			},
		},
		{ name = "heart, blur", shapes = { { blur = 1, shapes = { { d = HEART, fill = hex("F5313F") } } } } },
		{
			name = "gradient, blur",
			shapes = { { blur = 1, shapes = { { d = HEART, fill = GRADIENT } } } },
		},
		{
			name = "gradient, linear",
			shapes = {
				{ blur = 1, colorInterpolationFilters = "linearRGB", shapes = { { d = HEART, fill = GRADIENT } } },
			},
		},
		{
			name = "heart, spread",
			shapes = {
				{
					shadows = { { color = hex("000000"), opacity = 0.4, y = 1, blur = 1, spread = 1 } },
					shapes = { { d = HEART, fill = GRADIENT } },
				},
			},
		},
		{
			name = "heart, turned",
			shapes = {
				{
					transform = { 0.96, 0.28, -0.28, 0.96, 3, -3 },
					blur = Vector2.new(1, 0),
					shapes = { { d = HEART, fill = hex("F5313F") } },
				},
			},
		},
	}

	print(string.format("%-20s%10s%10s%10s", "ms", "48 px", "96 px", "256 px"))
	for _, icon in ICONS do
		local line = string.format("%-20s", icon.name)
		for _, size in { 48, 96, 256 } do
			local drawing = { width = 24, height = 24, shapes = icon.shapes }
			local times = {}
			for turn = 1, 15 do
				local start = Context.HostElapsedSeconds()
				draw.draw(drawing, icon.look or {}, size, size, icon.plain or false)
				times[turn] = Context.HostElapsedSeconds() - start
			end
			table.sort(times)
			line ..= string.format("%10.2f", times[8] * 1000)
		end
		print(line)
	end
	print("@done")
end
