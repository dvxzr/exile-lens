-- Функции для дерева умений. Геометрия связей повторяет PassiveTree.lua из PoB:
-- дуга по орбите, если она задана, иначе прямая.
local json = require "dkjson"
local lens = {}

local function shown(node)
	return node.x and node.group and not node.isProxy and not node.group.isProxy and node.type ~= "OnlyImage"
end

function lens.tree()
	local spec = build.spec
	local tree = spec.tree
	local nodes, edges = {}, {}
	-- В каком файле и под каким номером лежит картинка узла.
	local icons = {}
	for file, list in pairs(tree.ddsCoords or {}) do
		if file:match("^skills_") then
			for name, index in pairs(list) do
				if type(index) == "number" then
					icons[name] = icons[name] or {}
					icons[name][file] = index
				end
			end
		end
	end
	-- Обычным узлам хватает мелкой картинки, остальным нужна самая крупная из доступных.
	local SMALL = "skills_64_64_BC1.dds.zst"
	local LARGE = { "skills_176_176_BC1.dds.zst", "skills_172_172_BC1.dds.zst", "skills_128_128_BC1.dds.zst" }
	local function pick(node)
		local list = node.icon and icons[node.icon]
		if not list then return end
		if node.type == "Normal" and list[SMALL] then return SMALL, list[SMALL] end
		for _, file in ipairs(LARGE) do
			if list[file] then return file, list[file] end
		end
		if list[SMALL] then return SMALL, list[SMALL] end
	end
	for id, node in pairs(spec.nodes) do
		if shown(node) then
			local iconFile, iconIndex = pick(node)
			nodes[#nodes + 1] = {
				id = id, x = node.x, y = node.y, size = node.size or 0, kind = node.type,
				name = node.dn or node.name or "", stats = node.sd or {}, asc = node.ascendancyName,
				icon_file = iconFile, icon_index = iconIndex, attr = node.isAttribute and true or nil,
			}
		end
	end
	for id, node in pairs(spec.nodes) do
		for _, connection in pairs(node.connections or {}) do
			local other = spec.nodes[connection.id]
			if other and other ~= node and shown(node) and shown(other)
				and node.ascendancyName == other.ascendancyName
				and node.classesStart == nil and other.classesStart == nil then
				local edge = { a = id, b = connection.id }
				local orbit = math.abs(connection.orbit or 0)
				if orbit ~= 0 and tree.orbitRadii[orbit + 1] then
					local r = tree.orbitRadii[orbit + 1] * tree.scaleImage
					local dx, dy = other.x - node.x, other.y - node.y
					local dist = math.sqrt(dx * dx + dy * dy)
					if dist < r * 2 then
						local perp = math.sqrt(r * r - dist * dist / 4) * (connection.orbit > 0 and 1 or -1)
						edge.cx = node.x + dx / 2 + perp * (dy / dist)
						edge.cy = node.y + dy / 2 - perp * (dx / dist)
						edge.r = r
					end
				elseif node.g == other.g and node.o == other.o then
					edge.cx = node.group.x * tree.scaleImage
					edge.cy = node.group.y * tree.scaleImage
					edge.r = tree.orbitRadii[node.o + 1] * tree.scaleImage
				end
				edges[#edges + 1] = edge
			end
		end
	end
	return json.encode({ version = tree.treeVersion, nodes = nodes, edges = edges })
end

function lens.state()
	local spec = build.spec
	local alloc = {}
	for id in pairs(spec.allocNodes) do alloc[#alloc + 1] = id end
	local used, ascUsed = spec:CountAllocNodes()
	return json.encode({
		alloc = alloc, used = used, asc_used = ascUsed,
		ascendancy = spec.curAscendClassBaseName ~= "None" and spec.curAscendClassBaseName or nil,
	})
end

function lens.toggle(id)
	local spec = build.spec
	local node = spec.nodes[id]
	if not node or node.type == "ClassStart" or node.type == "AscendClassStart" then return false end
	if node.alloc then
		spec:DeallocNode(node)
	elseif node.path then
		spec:AllocNode(node)
	else
		return false
	end
	spec:AddUndoState()
	build.buildFlag = true
	runCallback("OnFrame")
	return true
end

local KEYS = { "CombinedDPS", "TotalDPS", "AverageHit", "Speed", "CritChance", "Life", "EnergyShield", "Mana", "Spirit",
	"Armour", "Evasion", "FireResist", "ColdResist", "LightningResist", "ChaosResist", "Str", "Dex", "Int" }

-- Какие итоги расчёта отличаются между двумя результатами.
function lens.diff(before, after)
	local changes = {}
	for _, key in ipairs(KEYS) do
		local a, b = before[key] or 0, after[key] or 0
		if type(a) == "number" and type(b) == "number" and a ~= b then
			changes[#changes + 1] = { key = key, before = a, after = b }
		end
	end
	return changes
end

-- Что изменится, если взять узел вместе с путём до него или убрать вместе с зависимыми.
function lens.preview(id)
	local spec = build.spec
	local node = spec.nodes[id]
	if not node then return json.encode({ path = {}, changes = {} }) end
	local path = (node.alloc and node.depends) or node.path or {}
	local ids, set = {}, {}
	for _, n in ipairs(path) do
		ids[#ids + 1] = n.id
		set[n] = true
	end
	local changes = {}
	if #ids > 0 and node.type ~= "ClassStart" and node.type ~= "AscendClassStart" then
		local calcFunc, base = build.calcsTab:GetMiscCalculator(build)
		local out = calcFunc(node.alloc and { removeNodes = set } or { addNodes = set })
		changes = lens.diff(base, out)
	end
	return json.encode({ path = ids, removing = node.alloc and true or false, changes = changes })
end

return lens
