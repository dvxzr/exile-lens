-- Вещи: что надето, что даёт каждая вещь и каждая её строка, примерка вещи из текста.
local json = require "dkjson"
local lens = __lensTree

local SLOTS = { "Weapon 1", "Weapon 2", "Helmet", "Body Armour", "Gloves", "Boots", "Amulet", "Ring 1", "Ring 2", "Belt" }
local GROUPS = { { "enchant", "enchantModLines" }, { "rune", "runeModLines" }, { "implicit", "implicitModLines" }, { "explicit", "explicitModLines" } }

local function equipped(slotName)
	local slot = build.itemsTab.slots[slotName]
	return slot and slot.selItemId ~= 0 and build.itemsTab.items[slot.selItemId] or nil
end

local function title(item)
	local base = (item.baseName or ""):gsub(" %(.+%)", "")
	if item.title then return item.title, base end
	return (item.namePrefix or "") .. base .. (item.nameSuffix or ""), base
end

local function brief(slotName, item)
	local name, base = title(item)
	return { slot = slotName, name = name, base = base, rarity = item.rarity, kind = item.type }
end

-- Список слотов. У надетой вещи посчитано, что она даёт: разница между билдом без неё и с ней.
function lens.slots()
	local calcFunc, base = build.calcsTab:GetMiscCalculator(build)
	local out = {}
	for _, slotName in ipairs(SLOTS) do
		local entry = { slot = slotName }
		local item = equipped(slotName)
		if item and item.base then
			entry.item = brief(slotName, item)
			entry.item.changes = lens.diff(calcFunc({ repSlotName = slotName, repItem = nil }), base)
		end
		out[#out + 1] = entry
	end
	return json.encode(out)
end

local function props(item)
	local list = {}
	local function add(key, value) if value and value ~= 0 then list[#list + 1] = { key = key, value = value } end end
	add("Quality", item.quality)
	local a = item.armourData
	if a then
		add("Armour", a.Armour)
		add("Evasion", a.Evasion)
		add("EnergyShield", a.EnergyShield)
	end
	local w = item.weaponData and item.weaponData[1]
	if w and (w.TotalDPS or 0) > 0 then
		for _, key in ipairs({ "PhysicalMin", "PhysicalMax", "FireMin", "FireMax", "ColdMin", "ColdMax", "LightningMin", "LightningMax", "ChaosMin", "ChaosMax",
			"CritChance", "AttackRate", "PhysicalDPS", "ElementalDPS", "TotalDPS" }) do
			add(key, w[key])
		end
	end
	return list
end

-- Карточка вещи. `withItem` это расчёт билда с этой вещью в слоте, `calcWith` считает билд с другой вещью на её месте.
local function detail(slotName, item, withItem, calcWith)
	local d = brief(slotName, item)
	d.props = props(item)
	d.lines = {}
	local raw = item:BuildRaw()
	for _, group in ipairs(GROUPS) do
		for index, modLine in ipairs(item[group[2]] or {}) do
			local text = itemLib.formatModLine(modLine)
			if text then
				local line = { text = text, group = group[1], unsupported = modLine.extra and true or nil, changes = {} }
				-- Та же вещь без этой строки показывает, сколько строка даёт.
				local ok, copy = pcall(function()
					local c = new("Item"):Item(raw)
					table.remove(c[group[2]], index)
					c:BuildAndParseRaw()
					return c
				end)
				if ok and copy and copy.base then
					line.changes = lens.diff(calcWith(copy), withItem)
				end
				d.lines[#d.lines + 1] = line
			end
		end
	end
	return d
end

function lens.item(slotName)
	local item = equipped(slotName)
	if not item or not item.base then return json.encode({ slot = slotName, empty = true }) end
	local calcFunc, base = build.calcsTab:GetMiscCalculator(build)
	local calcWith = function(other) return calcFunc({ repSlotName = slotName, repItem = other }) end
	local d = detail(slotName, item, base, calcWith)
	d.changes = lens.diff(calcFunc({ repSlotName = slotName, repItem = nil }), base)
	return json.encode(d)
end

local function parse(raw)
	local ok, item = pcall(function() return new("Item"):Item(raw) end)
	if ok and item and item.base then return item end
	return nil, ok and "no base" or tostring(item)
end

-- Примерка: что изменится, если надеть вещь из текста вместо текущей. Билд не меняется.
function lens.try_item(slotName, raw)
	local item = parse(raw)
	if not item then return json.encode({ slot = slotName, unreadable = true }) end
	if not build.itemsTab:IsItemValidForSlot(item, slotName) then
		local name, base = title(item)
		return json.encode({ slot = slotName, wrong_slot = true, name = name, base = base, rarity = item.rarity, kind = item.type })
	end
	item:BuildModList()
	local calcFunc, base = build.calcsTab:GetMiscCalculator(build)
	local calcWith = function(other) return calcFunc({ repSlotName = slotName, repItem = other }) end
	local withItem = calcWith(item)
	local d = detail(slotName, item, withItem, calcWith)
	d.changes = lens.diff(base, withItem)
	return json.encode(d)
end

function lens.equip(slotName, raw)
	local slot = build.itemsTab.slots[slotName]
	local item, why = parse(raw)
	if not item then return "unreadable: " .. tostring(why) end
	if not slot then return "no slot " .. tostring(slotName) end
	if not build.itemsTab:IsItemValidForSlot(item, slotName) then return "wrong slot for " .. tostring(item.type) end
	build.itemsTab:AddItem(item, true)
	slot:SetSelItemId(item.id)
	build.itemsTab:PopulateSlots()
	build.itemsTab:AddUndoState()
	build.buildFlag = true
	runCallback("OnFrame")
	return "ok"
end

return lens
