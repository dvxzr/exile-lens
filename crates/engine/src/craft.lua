-- Сборка своей вещи: базы для слота, свойства с уровнями и что даст каждое из них.
local json = require "dkjson"
local lens = __lensTree

local SLOT_TYPES = {
	["Helmet"] = { Helmet = true }, ["Body Armour"] = { ["Body Armour"] = true }, ["Gloves"] = { Gloves = true },
	["Boots"] = { Boots = true }, ["Amulet"] = { Amulet = true }, ["Ring 1"] = { Ring = true }, ["Ring 2"] = { Ring = true },
	["Belt"] = { Belt = true }, ["Weapon 2"] = { Focus = true, Shield = true, Buckler = true, Quiver = true },
}

local function fits(slotName, base)
	if base.hidden then return false end
	-- В гнездо дерева идёт любой самоцвет, кроме вневременных: у них нет собираемых свойств.
	if lens.socket_of(slotName) then return base.type == "Jewel" and base.subType ~= "Timeless" end
	if slotName == "Weapon 1" then return base.weapon ~= nil or base.type == "Wand" or base.type == "Staff" or base.type == "Sceptre" end
	local types = SLOT_TYPES[slotName]
	return types and types[base.type] or false
end

local function plain(text)
	return (tostring(text or ""):gsub("%^x%x%x%x%x%x%x", ""):gsub("%^%d", ""))
end

-- Базы, которые надеваются в слот, от самых высокоуровневых.
function lens.craft_bases(slotName)
	local list = {}
	for key, base in pairs(data.itemBases) do
		if fits(slotName, base) and base.name then
			local b = { name = base.name, kind = base.type, level = base.req and base.req.level or 1 }
			if base.armour then
				b.armour, b.evasion, b.energy_shield = base.armour.Armour, base.armour.Evasion, base.armour.EnergyShield
			end
			if base.weapon then
				b.phys_min, b.phys_max = base.weapon.PhysicalMin, base.weapon.PhysicalMax
				b.crit, b.rate = base.weapon.CritChanceBase, base.weapon.AttackRateBase
			end
			if base.implicit then b.implicit = plain(base.implicit) end
			list[#list + 1] = b
		end
	end
	table.sort(list, function(a, b)
		if a.level ~= b.level then return a.level > b.level end
		return a.name < b.name
	end)
	return json.encode(list)
end

-- Свойства, которые могут выпасть на базе, собранные в семейства с уровнями: первый уровень лучший.
local function families(item)
	local groups, order = {}, {}
	for id, mod in pairs(item.affixes or {}) do
		if (mod.type == "Prefix" or mod.type == "Suffix") and item:GetModSpawnWeight(mod) > 0 then
			local key = mod.type .. ":" .. tostring(mod.group)
			local family = groups[key]
			if not family then
				family = { key = key, group = tostring(mod.group), prefix = mod.type == "Prefix", tiers = {}, order = mod.statOrder and mod.statOrder[1] or 0 }
				groups[key] = family
				order[#order + 1] = family
			end
			local lines = {}
			for _, line in ipairs(mod) do lines[#lines + 1] = line end
			family.tiers[#family.tiers + 1] = { id = id, level = mod.level or 1, text = table.concat(lines, " / ") }
		end
	end
	for _, family in ipairs(order) do
		table.sort(family.tiers, function(a, b)
			if a.level ~= b.level then return a.level > b.level end
			return a.id > b.id
		end)
	end
	table.sort(order, function(a, b)
		if a.prefix ~= b.prefix then return a.prefix end
		if a.order ~= b.order then return a.order < b.order end
		return a.key < b.key
	end)
	return order, groups
end

-- Собирает вещь из базы и выбранных свойств: { { id = ..., range = 0..1 }, ... }.
local function assemble(baseName, chosen)
	-- Вещь описывается текстом в том же виде, в каком PoB сам сохраняет собранные вещи.
	local probe = new("Item"):Item("Rarity: RARE\nNew Item\n" .. baseName)
	if not probe.base then return nil end
	local lines = { "Rarity: RARE", "New Item", baseName, "Crafted: true" }
	local count = { Prefix = 0, Suffix = 0 }
	for _, pick in ipairs(chosen) do
		local mod = probe.affixes and probe.affixes[pick.id]
		if mod and count[mod.type] and count[mod.type] < 3 then
			count[mod.type] = count[mod.type] + 1
			lines[#lines + 1] = string.format("%s: {range:%.3f}%s", mod.type, pick.range or 0.5, pick.id)
		end
	end
	local item = new("Item"):Item(table.concat(lines, "\n"))
	if not item.base then return nil end
	-- При чтении PoB запоминает выбранные свойства, но строки вещи из них строит только по просьбе.
	item:Craft()
	item:BuildModList()
	return item
end

function lens.craft(slotName, baseName, chosenJson)
	local chosen = json.decode(chosenJson) or {}
	local item = assemble(baseName, chosen)
	if not item then return json.encode({ failed = true }) end
	local order, groups = families(item)
	-- Какие семейства уже выбраны и сколько места осталось.
	local used, count = {}, { [true] = 0, [false] = 0 }
	for _, pick in ipairs(chosen) do
		local mod = item.affixes[pick.id]
		if mod then
			local key = mod.type .. ":" .. tostring(mod.group)
			if groups[key] and not used[key] then
				used[key] = pick.id
				count[mod.type == "Prefix"] = count[mod.type == "Prefix"] + 1
			end
		end
	end
	local calcFunc = build.calcsTab:GetMiscCalculator(build)
	local now = calcFunc({ repSlotName = slotName, repItem = item })
	for _, family in ipairs(order) do
		family.order = nil
		if used[family.key] then
			for index, tier in ipairs(family.tiers) do
				if tier.id == used[family.key] then family.chosen = index end
			end
		elseif count[family.prefix] < 3 then
			-- Что даст лучший уровень этого свойства, если добавить его к уже собранному.
			local more = {}
			for _, pick in ipairs(chosen) do more[#more + 1] = pick end
			more[#more + 1] = { id = family.tiers[1].id, range = 0.5 }
			local ok, with = pcall(assemble, baseName, more)
			if ok and with then
				family.gain = lens.diff(now, calcFunc({ repSlotName = slotName, repItem = with }))
			end
		else
			family.blocked = true
		end
	end
	return json.encode({ raw = item:BuildRaw(), families = order })
end
