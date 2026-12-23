-- Что усилит основное умение: уникальные вещи из базы игры и узлы дерева рядом с уже взятыми.
local json = require "dkjson"
local lens = __lensTree

local SLOTS = { "Weapon 1", "Weapon 2", "Helmet", "Body Armour", "Gloves", "Boots", "Amulet", "Ring 1", "Ring 2", "Belt" }

local function dps(out) return math.max(out.CombinedDPS or 0, out.TotalDPS or 0) end

local function worn(slotName)
	local slot = build.itemsTab.slots[slotName]
	local item = slot and slot.selItemId ~= 0 and build.itemsTab.items[slot.selItemId]
	if not item then return nil end
	return item.title or ((item.namePrefix or "") .. (item.baseName or "") .. (item.nameSuffix or ""))
end

function lens.suggestions()
	local calcFunc, base = build.calcsTab:GetMiscCalculator(build)
	local now = dps(base)
	local result = { items = {}, nodes = {} }
	if now <= 0 then return json.encode(result) end

	-- Каждая уникальная вещь примеряется в слот, где она даёт больше всего урона.
	local items = {}
	for _, item in pairs(main.uniqueDB.list or {}) do
		if item.base and ((item.requirements and item.requirements.level) or 0) <= (build.characterLevel or 1) then
			local best
			for _, slotName in ipairs(SLOTS) do
				if build.itemsTab:IsItemValidForSlot(item, slotName) then
					local out = calcFunc({ repSlotName = slotName, repItem = item })
					if not best or dps(out) > dps(best.out) then best = { slot = slotName, out = out } end
				end
			end
			if best and dps(best.out) > now * 1.005 then
				items[#items + 1] = { item = item, slot = best.slot, out = best.out, gain = dps(best.out) / now }
			end
		end
	end
	table.sort(items, function(a, b) return a.gain > b.gain end)
	for i = 1, math.min(#items, 8) do
		local e = items[i]
		result.items[i] = {
			slot = e.slot, name = e.item.title or e.item.name, base = (e.item.baseName or ""):gsub(" %(.+%)", ""),
			rarity = e.item.rarity, raw = e.item:BuildRaw(), replaces = worn(e.slot), changes = lens.diff(base, e.out),
		}
	end

	-- Значимые узлы не дальше восьми очков: выгоднее тот, что даёт больше урона за одно очко.
	local nodes = {}
	for id, node in pairs(build.spec.nodes) do
		if node.type == "Notable" and not node.alloc and not node.ascendancyName and node.path and #node.path >= 1 and #node.path <= 8 then
			local set = {}
			for _, p in ipairs(node.path) do set[p] = true end
			local out = calcFunc({ addNodes = set })
			local gain = dps(out) / now - 1
			if gain > 0.003 then
				nodes[#nodes + 1] = { id = id, name = node.dn or node.name, points = #node.path, out = out, per_point = gain / #node.path }
			end
		end
	end
	table.sort(nodes, function(a, b) return a.per_point > b.per_point end)
	for i = 1, math.min(#nodes, 6) do
		local e = nodes[i]
		result.nodes[i] = { id = e.id, name = e.name, points = e.points, changes = lens.diff(base, e.out) }
	end
	return json.encode(result)
end
