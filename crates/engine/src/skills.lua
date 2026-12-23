-- Умения: группы камней, вклад каждого камня поддержки, подбор новых по урону, изменение камней.
local json = require "dkjson"
local lens = __lensTree

local function dps(out) return math.max(out.CombinedDPS or 0, out.TotalDPS or 0) end

local function groups() return build.skillsTab.socketGroupList or {} end

local function recalc()
	build.buildFlag = true
	runCallback("OnFrame")
end

local function is_support(gem)
	local effect = gem.gemData and gem.gemData.grantedEffect
	return effect and effect.support and true or false
end

local function max_level(gem)
	local effect = gem.gemData and gem.gemData.grantedEffect
	return effect and effect.levels and #effect.levels or 1
end

local function gem_by_name(name)
	for _, gemData in pairs(data.gems) do
		if gemData.name == name then return gemData end
	end
end

local function new_gem(gemData)
	return {
		level = gemData.naturalMaxLevel or 1, quality = 0, count = 1, enabled = true, enableGlobal1 = true, enableGlobal2 = true,
		gemId = gemData.id, nameSpec = gemData.name, skillId = gemData.grantedEffectId, corrupted = false, corruptLevel = 0,
	}
end

-- Название активного умения группы: первый включённый камень, который не поддержка.
local function title(group)
	for _, gem in ipairs(group.gemList or {}) do
		if gem.gemData and not is_support(gem) and (gem.nameSpec or "") ~= "" then return gem.nameSpec end
	end
	return group.label ~= "" and group.label or ""
end

-- Считает что-то так, будто группа основная, и возвращает основную на место.
local function as_main(index, fn)
	local main = build.mainSocketGroup
	if main ~= index then
		build.mainSocketGroup = index
		recalc()
	end
	local ok, result = pcall(fn)
	if main ~= index then
		build.mainSocketGroup = main
		recalc()
	end
	if not ok then error(result, 0) end
	return result
end

-- Все группы камней. У группы `detail` посчитан вклад каждого камня поддержки:
-- разница между умением без этого камня и с ним.
function lens.skills(detail)
	local out = { groups = {}, main = build.mainSocketGroup }
	for index, group in ipairs(groups()) do
		-- Группы, которые дали вещи и узлы дерева, руками не меняются.
		if not group.source then
			local g = { index = index, main = index == build.mainSocketGroup, enabled = group.enabled ~= false, name = title(group), gems = {} }
			for slot, gem in ipairs(group.gemList or {}) do
				if (gem.nameSpec or "") ~= "" then
					g.gems[#g.gems + 1] = {
						slot = slot, name = gem.nameSpec, level = gem.level or 1, max_level = max_level(gem), quality = gem.quality or 0,
						support = is_support(gem), enabled = gem.enabled ~= false, changes = {},
					}
				end
			end
			out.groups[#out.groups + 1] = g
		end
	end
	-- Без номера подробности считаются для основного умения.
	detail = detail or build.mainSocketGroup
	local group = detail and groups()[detail]
	if group and not group.source then
		as_main(detail, function()
			local calcFunc, base = build.calcsTab:GetMiscCalculator(build)
			for _, g in ipairs(out.groups) do
				if g.index == detail then
					g.dps = dps(base)
					for _, info in ipairs(g.gems) do
						local gem = group.gemList[info.slot]
						if info.support and info.enabled then
							gem.enabled = false
							info.changes = lens.diff(calcFunc({}), base)
							gem.enabled = true
						end
					end
				end
			end
		end)
	end
	return json.encode(out)
end

-- Камни поддержки, которые подходят умению группы, и что даст каждый. Сначала самые выгодные по урону.
function lens.support_options(index)
	local group = groups()[index]
	local list = {}
	if not group or group.source then return json.encode(list) end
	as_main(index, function()
		local env = build.calcsTab.mainEnv
		local skill = env and env.player and env.player.mainSkill
		if not skill then return end
		local have = {}
		for _, gem in ipairs(group.gemList) do have[gem.nameSpec or ""] = true end
		local calcFunc, base = build.calcsTab:GetMiscCalculator(build)
		local slot = #group.gemList + 1
		for _, gemData in pairs(data.gems) do
			local effect = gemData.grantedEffect
			if effect and effect.support and not have[gemData.name] and not effect.hidden
				and calcLib.canGrantedEffectSupportActiveSkill(effect, skill) then
				local gem = new_gem(gemData)
				gem.gemData = gemData
				group.gemList[slot] = gem
				local ok, with = pcall(calcFunc, {})
				group.gemList[slot] = nil
				if ok then
					list[#list + 1] = { name = gemData.name, changes = lens.diff(base, with), gain = dps(with) - dps(base) }
				end
			end
		end
	end)
	table.sort(list, function(a, b)
		if a.gain ~= b.gain then return a.gain > b.gain end
		return a.name < b.name
	end)
	return json.encode(list)
end

-- Названия всех активных умений, из которых можно собрать новую группу.
function lens.active_skills()
	local list, seen = {}, {}
	for _, gemData in pairs(data.gems) do
		local effect = gemData.grantedEffect
		if effect and not effect.support and not effect.hidden and not effect.hideFromSideBar and gemData.name and not seen[gemData.name] then
			seen[gemData.name] = true
			list[#list + 1] = gemData.name
		end
	end
	table.sort(list)
	return json.encode(list)
end

local function changed(group)
	if group then build.skillsTab:ProcessSocketGroup(group) end
	build.skillsTab:AddUndoState()
	recalc()
	return true
end

function lens.add_support(index, name)
	local group, gemData = groups()[index], gem_by_name(name)
	if not group or group.source or not gemData or not gemData.grantedEffect.support then return false end
	for _, gem in ipairs(group.gemList) do
		if gem.nameSpec == name then return false end
	end
	table.insert(group.gemList, new_gem(gemData))
	return changed(group)
end

function lens.remove_gem(index, slot)
	local group = groups()[index]
	if not group or group.source or not group.gemList[slot] then return false end
	table.remove(group.gemList, slot)
	return changed(group)
end

function lens.set_gem_level(index, slot, level)
	local group = groups()[index]
	local gem = group and not group.source and group.gemList[slot]
	if not gem then return false end
	level = math.max(1, math.min(max_level(gem), math.floor(level)))
	if gem.level == level then return false end
	gem.level = level
	return changed(group)
end

function lens.set_gem_quality(index, slot, quality)
	local group = groups()[index]
	local gem = group and not group.source and group.gemList[slot]
	if not gem then return false end
	quality = math.max(0, math.min(20, math.floor(quality)))
	if (gem.quality or 0) == quality then return false end
	gem.quality = quality
	return changed(group)
end

-- Выключенный камень остаётся в группе, но в расчёте не участвует.
function lens.set_gem_enabled(index, slot, enabled)
	local group = groups()[index]
	local gem = group and not group.source and group.gemList[slot]
	if not gem or (gem.enabled ~= false) == enabled then return false end
	gem.enabled = enabled
	return changed(group)
end

-- Новая группа с одним активным умением. Возвращает её номер или 0.
function lens.add_skill(name)
	local gemData = gem_by_name(name)
	if not gemData or gemData.grantedEffect.support then return 0 end
	local group = { label = "", enabled = true, gemList = { new_gem(gemData) } }
	table.insert(build.skillsTab.socketGroupList, group)
	changed(group)
	return #build.skillsTab.socketGroupList
end

function lens.remove_group(index)
	local group = groups()[index]
	if not group or group.source then return false end
	table.remove(build.skillsTab.socketGroupList, index)
	-- Основное умение остаётся тем же, а если удалили его, основным становится первое.
	local main = build.mainSocketGroup or 1
	if main == index then
		build.mainSocketGroup = 1
	elseif main > index then
		build.mainSocketGroup = main - 1
	end
	return changed(nil)
end

return lens
