-- Функции для дерева умений. Геометрия связей повторяет PassiveTree.lua из PoB:
-- дуга по орбите, если она задана, иначе прямая.
local json = require "dkjson"
local lens = {}

local function shown(node)
	return node.x and node.group and not node.isProxy and not node.group.isProxy and node.type ~= "OnlyImage"
end

-- Слоты снаряжения. Гнездо самоцвета в дереве это тоже слот: он есть, пока гнездо взято.
-- После основного снаряжения идут второй набор оружия, фласки и обереги.
local GEAR = { "Weapon 1", "Weapon 2", "Helmet", "Body Armour", "Gloves", "Boots", "Amulet", "Ring 1", "Ring 2", "Belt",
	"Weapon 1 Swap", "Weapon 2 Swap", "Flask 1", "Flask 2", "Charm 1", "Charm 2", "Charm 3" }

function lens.socket_of(slotName)
	return tonumber(tostring(slotName):match("^Jewel (%d+)$"))
end

function lens.gear_slots()
	local list = {}
	for _, name in ipairs(GEAR) do
		if build.itemsTab.slots[name] then list[#list + 1] = name end
	end
	local sockets = {}
	for id in pairs(build.spec.allocNodes) do
		if build.itemsTab.sockets[id] then sockets[#sockets + 1] = id end
	end
	table.sort(sockets)
	for _, id in ipairs(sockets) do list[#list + 1] = "Jewel " .. id end
	return list
end

-- Вещь в слоте. Какой самоцвет стоит в гнезде, помнит дерево, а не слот.
function lens.equipped(slotName)
	local slot = build.itemsTab.slots[slotName]
	if not slot then return nil end
	local id = slot.selItemId
	local socket = lens.socket_of(slotName)
	if socket then
		local inTree = build.spec.jewels[socket]
		if inTree and inTree ~= 0 then id = inTree end
	end
	return id and id ~= 0 and build.itemsTab.items[id] or nil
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

-- Узлы характеристик: при взятии игрок выбирает силу, ловкость или интеллект.
local ATTR = { "Strength", "Dexterity", "Intelligence" }

local function attr_index(name)
	for i, attr in ipairs(ATTR) do
		if attr == name then return i end
	end
	return 0
end

-- Какую характеристику получают новые узлы: выбор пользователя, иначе та, что чаще взята в дереве,
-- иначе самая высокая у персонажа. PoB без выбора ставит силу любому классу.
function lens.attr_default()
	local spec = build.spec
	if spec.lensAttr then return spec.lensAttr end
	local count = { 0, 0, 0 }
	for _, node in pairs(spec.allocNodes) do
		local i = node.isAttribute and attr_index(node.dn) or 0
		if i > 0 then count[i] = count[i] + 1 end
	end
	local best = 1
	for i = 2, 3 do
		if count[i] > count[best] then best = i end
	end
	if count[best] > 0 then return best end
	local out = build.calcsTab.mainOutput or {}
	local values = { out.Str or 0, out.Dex or 0, out.Int or 0 }
	for i = 2, 3 do
		if values[i] > values[best] then best = i end
	end
	return best
end

function lens.set_attr_default(index)
	if index < 1 or index > #ATTR then return false end
	build.spec.lensAttr = index
	return true
end

-- Номер варианта узла для характеристики. В данных игры порядок вариантов у узлов один, но берём по имени.
local function option_index(spec, id, attr)
	return spec:GetAttributeIndexForNodeId(id, ATTR[attr])
end

local function unlocked(spec, option)
	if not option.unlockedBy then return true end
	for _, id in ipairs(option.unlockedBy) do
		if spec.allocNodes[id] then return true end
	end
	return false
end

-- Копия узла с выбранным вариантом, как её делает SwitchAttributeNode, но без записи в билд.
local function with_option(spec, id, index)
	local node = copyTableSafe(spec.tree.nodes[id], true, true)
	local option = node.options and node.options[index]
	if not option then return nil end
	spec:ReplaceNode(node, option)
	spec.tree:ProcessStats(node)
	return node
end

-- Меняет характеристику взятого узла.
function lens.set_attr(id, index)
	local spec = build.spec
	local node = spec.nodes[id]
	if not node or not node.isAttribute or not node.alloc then return false end
	local option = node.options and node.options[index]
	if not option or not unlocked(spec, option) or node.dn == option.dn then return false end
	spec:SwitchAttributeNode(id, index)
	spec:BuildAllDependsAndPaths()
	spec:AddUndoState()
	build.buildFlag = true
	runCallback("OnFrame")
	return true
end

-- Ставит одну характеристику всем взятым узлам характеристик. Возвращает, сколько узлов изменилось.
function lens.set_attr_all(attr)
	local spec = build.spec
	local changed = 0
	for id, node in pairs(spec.allocNodes) do
		if node.isAttribute then
			local index = option_index(spec, id, attr)
			if index > 0 and node.dn ~= ATTR[attr] then
				spec:SwitchAttributeNode(id, index)
				changed = changed + 1
			end
		end
	end
	if changed > 0 then
		spec:BuildAllDependsAndPaths()
		spec:AddUndoState()
		build.buildFlag = true
		runCallback("OnFrame")
	end
	return changed
end

-- Варианты взятого узла характеристики и что изменит каждый.
function lens.attr_options(id)
	local spec = build.spec
	local node = spec.nodes[id]
	local list = {}
	if node and node.isAttribute and node.alloc then
		local calcFunc, base = build.calcsTab:GetMiscCalculator(build)
		for index, option in ipairs(node.options or {}) do
			if unlocked(spec, option) then
				local current = node.dn == option.dn
				local changes = {}
				if not current then
					local other = with_option(spec, id, index)
					if other then
						changes = lens.diff(base, calcFunc({ removeNodes = { [node] = true }, addNodes = { [other] = true } }))
					end
				end
				list[#list + 1] = {
					index = index, name = option.dn or "", attr = attr_index(option.dn),
					stats = option.sd or {}, current = current, changes = changes,
				}
			end
		end
	end
	return json.encode({ id = id, options = list })
end

function lens.state()
	local spec = build.spec
	local alloc, attrs, sockets, rings = {}, {}, {}, {}
	local reach = data.gameConstants["PassiveTreeJewelDistanceMultiplier"] or 1
	for id, node in pairs(spec.allocNodes) do
		alloc[#alloc + 1] = id
		if node.isAttribute then attrs[#attrs + 1] = { id, attr_index(node.dn) } end
		if build.itemsTab.sockets[id] then
			local item = lens.equipped("Jewel " .. id)
			local name = item and (item.title or ((item.namePrefix or "") .. (item.baseName or "") .. (item.nameSuffix or ""))) or ""
			sockets[#sockets + 1] = { id, name }
			-- Самоцвет с радиусом действует на узлы вокруг гнезда: окно рисует это кольцо.
			local radius = item and data.jewelRadius[spec:GetJewelRadiusIndex(item) or 0]
			if radius then rings[#rings + 1] = { id, radius.inner * reach, radius.outer * reach } end
		end
	end
	local used, ascUsed = spec:CountAllocNodes()
	return json.encode({
		alloc = alloc, attrs = attrs, sockets = sockets, rings = rings, attr_default = lens.attr_default(), used = used, asc_used = ascUsed,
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
		-- Узлы характеристик на пути получают выбранную характеристику, а не силу по умолчанию.
		spec.attributeIndex = lens.attr_default()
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
	local attr = lens.attr_default()
	for _, n in ipairs(path) do
		ids[#ids + 1] = n.id
		-- Невзятый узел характеристики ещё пустой: считаем его с той характеристикой, которую он получит.
		local chosen = not node.alloc and n.isAttribute and with_option(spec, n.id, option_index(spec, n.id, attr))
		set[chosen or n] = true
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
