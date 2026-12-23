-- Сравнение с другим билдом и путь к нему: какие части отличаются и что даст каждая,
-- если переносить их в свой билд по одной, начиная с самой выгодной по урону.
local json = require "dkjson"
local lens = __lensTree

local SLOTS = { "Weapon 1", "Weapon 2", "Helmet", "Body Armour", "Gloves", "Boots", "Amulet", "Ring 1", "Ring 2", "Belt",
	"Weapon 1 Swap", "Weapon 2 Swap", "Flask 1", "Flask 2", "Charm 1", "Charm 2", "Charm 3" }
local SECTIONS = { tree = "Tree", skills = "Skills", config = "Config" }
local STATS = { "CombinedDPS", "TotalDPS", "AverageHit", "Speed", "CritChance", "CritMultiplier", "Life", "EnergyShield", "Mana", "Spirit",
	"Armour", "Evasion", "FireResist", "ColdResist", "LightningResist", "ChaosResist", "Str", "Dex", "Int" }

local function recalc()
	build.buildFlag = true
	runCallback("OnFrame")
end

local function numbers(out)
	local t = {}
	for _, key in ipairs(STATS) do
		local v = out[key]
		if type(v) == "number" and v == v and v ~= math.huge and v ~= -math.huge then t[key] = v end
	end
	return t
end

local function dps(out) return math.max(out.CombinedDPS or 0, out.TotalDPS or 0) end

local equipped = lens.equipped

local function itemInfo(slotName, item)
	local base = (item.baseName or ""):gsub(" %(.+%)", "")
	local name = item.title or ((item.namePrefix or "") .. base .. (item.nameSuffix or ""))
	local lines = {}
	for _, list in ipairs({ "enchantModLines", "runeModLines", "implicitModLines", "explicitModLines" }) do
		for _, modLine in ipairs(item[list] or {}) do
			local text = itemLib.formatModLine(modLine)
			if text then lines[#lines + 1] = text end
		end
	end
	return { slot = slotName, name = name, base = base, rarity = item.rarity, lines = lines }
end

-- Раздел билда в том виде, в каком PoB его сохраняет.
local function saveSection(elem)
	local node = { elem = elem, attrib = {} }
	build.savers[elem]:Save(node)
	return node
end

local function sectionText(node)
	return node and (common.xml.ComposeXML(node)) or ""
end

-- Снимок билда: всё, что нужно показать и перенести.
local function snapshot()
	local spec = build.spec
	local env = build.calcsTab.mainEnv
	local skill = env and env.player and env.player.mainSkill
	local s = {
		class = spec.curClassName or "", ascendancy = spec.curAscendClassBaseName ~= "None" and spec.curAscendClassBaseName or "",
		level = build.characterLevel or 1,
		skill = skill and skill.activeEffect and skill.activeEffect.grantedEffect.name or "",
		stats = numbers(build.calcsTab.mainOutput or {}),
		items = {}, raws = {}, notables = {}, alloc = {}, groups = {},
		points = (spec:CountAllocNodes()),
		main = build.mainSocketGroup,
		sections = {},
	}
	local art = (spec.tree.ddsCoords or {})["ascendancy-background_1500_1500_BC7.dds.zst"] or {}
	s.art_index = (s.ascendancy ~= "" and art["Classes" .. s.ascendancy]) or art["Classes" .. s.class]
	s.tree_version = spec.tree.treeVersion
	for _, slotName in ipairs(lens.gear_slots()) do
		local item = equipped(slotName)
		if item and item.base then
			s.items[#s.items + 1] = itemInfo(slotName, item)
			s.raws[slotName] = item:BuildRaw()
		end
	end
	for id, node in pairs(spec.allocNodes) do
		s.alloc[id] = true
		if (node.type == "Notable" or node.type == "Keystone") and not node.ascendancyName then
			s.notables[#s.notables + 1] = node.dn or node.name
		end
	end
	table.sort(s.notables)
	for index, group in ipairs(build.skillsTab.socketGroupList or {}) do
		local gems = {}
		for _, gem in ipairs(group.gemList or {}) do
			if gem.enabled ~= false and (gem.nameSpec or "") ~= "" then
				local effect = gem.gemData and gem.gemData.grantedEffect
				gems[#gems + 1] = { name = gem.nameSpec, level = gem.level or 0, support = effect and effect.support and true or false }
			end
		end
		if #gems > 0 then s.groups[#s.groups + 1] = { main = index == build.mainSocketGroup, gems = gems } end
	end
	for part, elem in pairs(SECTIONS) do s.sections[part] = saveSection(elem) end
	return s
end

-- Загружает раздел в текущий билд. Для дерева заодно переносится уровень персонажа, для умений основное умение.
local function applySection(part, from)
	local saver = build.savers[SECTIONS[part]]
	saver:Load(from.sections[part], "")
	if saver.PostLoad then saver:PostLoad() end
	if part == "tree" then
		-- Раздел дерева помнит самоцветы по номерам вещей другого билда. В своём билде под этими
		-- номерами лежат другие вещи, поэтому гнёздам возвращаются свои самоцветы.
		for nodeId, slot in pairs(build.itemsTab.sockets) do
			build.spec.jewels[nodeId] = slot.selItemId
		end
		build.spec:BuildClusterJewelGraphs()
		build.characterLevel = from.level
		build.characterLevelAutoMode = false
	elseif part == "skills" then
		build.mainSocketGroup = from.main or 1
	elseif part == "config" then
		build.configTab:BuildModList()
	end
	recalc()
end

local function applyItem(slotName, raw)
	local slot = build.itemsTab.slots[slotName]
	if not slot then return end
	if raw then
		local item = new("Item"):Item(raw)
		build.itemsTab:AddItem(item, true)
		slot:SetSelItemId(item.id)
	else
		slot:SetSelItemId(0)
	end
	build.itemsTab:PopulateSlots()
	recalc()
end

local function applyPart(part, from)
	if SECTIONS[part] then applySection(part, from) else applyItem(part, from.raws[part]) end
end

local function sameSet(a, b)
	for k in pairs(a) do if not b[k] then return false end end
	for k in pairs(b) do if not a[k] then return false end end
	return true
end

-- Чем текущий билд отличается от другого.
local function differing(mine, other)
	local parts = {}
	for _, slotName in ipairs(SLOTS) do
		if mine.raws[slotName] ~= other.raws[slotName] then parts[#parts + 1] = slotName end
	end
	-- Самоцветы: гнездо считается, если у другого билда оно взято. Свой самоцвет в гнезде,
	-- которого у другого нет, перестанет работать сам, когда перенесётся дерево.
	local sockets, seen = {}, {}
	for _, side in ipairs({ mine, other }) do
		for slotName in pairs(side.raws) do
			local id = lens.socket_of(slotName)
			if id and not seen[id] and other.alloc[id] and mine.raws[slotName] ~= other.raws[slotName] then
				seen[id] = true
				sockets[#sockets + 1] = id
			end
		end
	end
	table.sort(sockets)
	for _, id in ipairs(sockets) do parts[#parts + 1] = "Jewel " .. id end
	if mine.class ~= other.class or mine.ascendancy ~= other.ascendancy or mine.level ~= other.level or not sameSet(mine.alloc, other.alloc) then
		parts[#parts + 1] = "tree"
	end
	if sectionText(mine.sections.skills) ~= sectionText(other.sections.skills) or mine.main ~= other.main then parts[#parts + 1] = "skills" end
	if sectionText(mine.sections.config) ~= sectionText(other.sections.config) then parts[#parts + 1] = "config" end
	return parts
end

local function public(s)
	local alloc = {}
	for id in pairs(s.alloc) do alloc[#alloc + 1] = id end
	return { class = s.class, ascendancy = s.ascendancy, level = s.level, skill = s.skill, stats = s.stats, items = s.items,
		notables = s.notables, points = s.points, groups = s.groups, art_index = s.art_index, tree_version = s.tree_version, alloc = alloc }
end

local function restore(xml, name)
	loadBuildFromXML(xml, name)
end

function lens.compare(otherXml)
	local name = build.buildName
	local mineXml = build:SaveDB("compare")
	-- Свой билд тоже проходит через сохранение и загрузку, иначе одинаковые разделы
	-- отличались бы только тем, что один из них ещё ни разу не сохраняли.
	restore(mineXml, name)
	local mine = snapshot()
	local ok, other = pcall(function()
		loadBuildFromXML(otherXml, "")
		if __mainObject__.promptMsg then
			local msg = __mainObject__.promptMsg
			__mainObject__.promptMsg = nil
			error(msg, 0)
		end
		return snapshot()
	end)
	restore(mineXml, name)
	if not ok then return json.encode({ failed = tostring(other) }) end
	other.xml = otherXml
	lens.other = other

	-- Путь: на каждом круге берём часть, после которой урон выше всего, и переносим её по-настоящему.
	local steps = {}
	local todo = differing(mine, other)
	local now = numbers(build.calcsTab.mainOutput)
	local pathOk, pathErr = pcall(function()
		while #todo > 0 do
			local best
			-- Самоцвет ничего не даёт, пока его гнездо не взято: такой шаг ждёт, пока есть другие.
			local open = false
			for _, part in ipairs(todo) do
				local socket = lens.socket_of(part)
				if not socket or build.spec.allocNodes[socket] then open = true end
			end
			for index, part in ipairs(todo) do
				local out
				local socket = lens.socket_of(part)
				local waits = open and socket and not build.spec.allocNodes[socket]
				if SECTIONS[part] then
					local keep = { sections = { [part] = saveSection(SECTIONS[part]) }, level = build.characterLevel, main = build.mainSocketGroup }
					applySection(part, other)
					out = numbers(build.calcsTab.mainOutput)
					applySection(part, keep)
				else
					local calcFunc = build.calcsTab:GetMiscCalculator(build)
					local raw = other.raws[part]
					out = numbers(calcFunc({ repSlotName = part, repItem = raw and new("Item"):Item(raw) or nil }))
				end
				if not waits and (not best or dps(out) > dps(best.out)) then best = { index = index, part = part, out = out } end
			end
			table.remove(todo, best.index)
			applyPart(best.part, other)
			local after = numbers(build.calcsTab.mainOutput)
			local step = { part = best.part, dps = dps(after), changes = lens.diff(now, after) }
			for _, item in ipairs(other.items) do
				if item.slot == best.part then step.item = item end
			end
			steps[#steps + 1] = step
			now = after
		end
	end)
	-- Что осталось после всех шагов: флаконы, обереги, самоцветы и прочее, чего путь не переносит.
	local residual = lens.diff(now, other.stats)
	restore(mineXml, name)
	if not pathOk then return json.encode({ failed = tostring(pathErr) }) end

	local onlyMine, onlyOther = {}, {}
	local theirs = {}
	for _, n in ipairs(other.notables) do theirs[n] = true end
	local ours = {}
	for _, n in ipairs(mine.notables) do
		ours[n] = true
		if not theirs[n] then onlyMine[#onlyMine + 1] = n end
	end
	for _, n in ipairs(other.notables) do
		if not ours[n] then onlyOther[#onlyOther + 1] = n end
	end
	return json.encode({ mine = public(mine), other = public(other), steps = steps, residual = residual,
		only_mine = onlyMine, only_other = onlyOther })
end

-- Вещь другого билда, примеренная на свой: что она даст вместо надетой и вклад каждой её строки.
function lens.compare_item(slotName)
	local other = lens.other
	local raw = other and other.raws[slotName]
	if not raw then return json.encode({ slot = slotName, empty = true }) end
	return lens.try_item(slotName, raw)
end

-- Переносит часть другого билда в свой. `all` заменяет билд целиком.
function lens.take(part)
	local other = lens.other
	if not other then return false end
	if part == "all" then
		loadBuildFromXML(other.xml, build.buildName)
		return true
	end
	if not SECTIONS[part] and not build.itemsTab.slots[part] then return false end
	applyPart(part, other)
	return true
end
