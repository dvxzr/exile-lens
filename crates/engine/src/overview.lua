-- Обзор билда: что держит урон, что его поднимет, все умения и какой удар выдержит персонаж.
local json = require "dkjson"
local lens = __lensTree

local PROBES = {
	{ "damage", "10% increased Damage" },
	{ "speed", "10% increased Skill Speed" },
	{ "crit_chance", "10% increased Critical Hit Chance" },
	{ "crit_damage", "10% increased Critical Damage Bonus" },
	{ "penetration", "Damage Penetrates 10% Elemental Resistances" },
	{ "mana", "+100 to maximum Mana" },
	{ "life", "+100 to maximum Life" },
}
local TYPES = { "Physical", "Fire", "Cold", "Lightning", "Chaos" }

local function recalc()
	build.buildFlag = true
	runCallback("OnFrame")
end

local function copy(out)
	local t = {}
	for k, v in pairs(out) do t[k] = v end
	return t
end

function lens.overview()
	local spec = build.spec
	local calcFunc, base = build.calcsTab:GetMiscCalculator(build)
	base = copy(base)
	local o = { boosts = {}, skills = {}, max_hits = {} }
	-- Картина класса или восхождения лежит в общем файле под своим номером.
	local art = (spec.tree.ddsCoords or {})["ascendancy-background_1500_1500_BC7.dds.zst"] or {}
	local ascend = spec.curAscendClassBaseName ~= "None" and spec.curAscendClassBaseName or nil
	o.art_index = (ascend and art["Classes" .. ascend]) or art["Classes" .. tostring(spec.curClassName)]
	o.tree_version = spec.tree.treeVersion

	-- Всё дерево разом: что будет, если убрать все взятые узлы.
	local nodes, points = {}, 0
	for _, node in pairs(spec.allocNodes) do
		if node.type ~= "ClassStart" and node.type ~= "AscendClassStart" then
			nodes[node] = true
			points = points + 1
		end
	end
	o.tree_points = points
	o.tree = points > 0 and lens.diff(calcFunc({ removeNodes = nodes }), base) or {}

	-- Пробные свойства: что даст небольшая прибавка каждого вида.
	local tab = build.configTab
	local input = tab.configSets[tab.activeConfigSetId].input
	local old = input.customMods
	for _, probe in ipairs(PROBES) do
		input.customMods = (old and old ~= "" and (old .. "\n") or "") .. probe[2]
		tab:BuildModList()
		recalc()
		local changes = lens.diff(base, build.calcsTab.mainOutput)
		if #changes > 0 then o.boosts[#o.boosts + 1] = { kind = probe[1], changes = changes } end
	end
	input.customMods = old
	tab:BuildModList()

	-- Каждое умение считается так, будто оно основное.
	local main = build.mainSocketGroup
	for index, group in ipairs(build.skillsTab.socketGroupList or {}) do
		if group.enabled ~= false and #(group.gemList or {}) > 0 then
			build.mainSocketGroup = index
			recalc()
			local out = build.calcsTab.mainOutput
			local env = build.calcsTab.mainEnv
			local skill = env and env.player and env.player.mainSkill
			local name = skill and skill.activeEffect and skill.activeEffect.grantedEffect.name
			if name then
				local supports = {}
				for _, gem in ipairs(group.gemList) do
					local effect = gem.gemData and gem.gemData.grantedEffect
					if gem.enabled ~= false and effect and effect.support and (gem.nameSpec or "") ~= "" then supports[#supports + 1] = gem.nameSpec end
				end
				o.skills[#o.skills + 1] = {
					index = index, main = index == main, name = name, supports = supports,
					dps = math.max(out.CombinedDPS or 0, out.TotalDPS or 0), hit = out.AverageHit or 0,
					speed = out.Speed or 0, crit = out.CritChance or 0,
				}
			end
		end
	end
	build.mainSocketGroup = main
	recalc()

	for _, t in ipairs(TYPES) do
		o.max_hits[#o.max_hits + 1] = { kind = t, hit = base[t .. "MaximumHitTaken"] or 0, resist = base[t .. "Resist"] or 0 }
	end
	return json.encode(o)
end

-- Делает умение основным: по нему считается урон во всей программе.
function lens.set_main_skill(index)
	if not (build.skillsTab.socketGroupList or {})[index] then return false end
	build.mainSocketGroup = index
	recalc()
	return true
end
