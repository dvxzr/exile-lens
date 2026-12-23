-- Разбор урона основного умения: цепочка «база → урон в секунду» и источники каждого множителя.
local json = require "dkjson"
local lens = __lensTree

local TYPES = { "Physical", "Lightning", "Cold", "Fire", "Chaos" }
local ELEMENTAL = { Lightning = true, Cold = true, Fire = true }

-- Откуда пришло свойство: узел дерева, вещь, само умение или что-то ещё.
local function origin(source)
	source = tostring(source or "")
	local id = source:match("^Tree:(%d+)")
	if id then
		local node = build.spec.nodes[tonumber(id)]
		return "tree", node and (node.dn or node.name) or source
	end
	local item = source:match("^Item:%d+:(.+)$")
	if item then return "item", (item:gsub(",.*$", "")) end
	local skill = source:match("^Skill:(.+)$")
	if skill then return "skill", skill end
	return "other", source
end

-- Список источников одного вида свойств, одинаковые источники сложены.
local function sources(modList, cfg, modType, names)
	local rows, index = {}, {}
	for _, entry in ipairs(modList:Tabulate(modType, cfg, unpack(names))) do
		local value = entry.value
		if type(value) == "number" and value ~= 0 then
			local kind, label = origin(entry.mod.source)
			local key = kind .. "\0" .. label
			local row = index[key]
			if not row then
				row = { kind = kind, label = label, value = modType == "MORE" and 1 or 0 }
				index[key] = row
				rows[#rows + 1] = row
			end
			if modType == "MORE" then
				row.value = row.value * (1 + value / 100)
			else
				row.value = row.value + value
			end
		end
	end
	if modType == "MORE" then
		for _, row in ipairs(rows) do row.value = (row.value - 1) * 100 end
	end
	table.sort(rows, function(a, b) return math.abs(a.value) > math.abs(b.value) end)
	return rows
end

function lens.damage()
	local env = build.calcsTab.mainEnv
	local skill = env and env.player and env.player.mainSkill
	local o = build.calcsTab.mainOutput
	if not skill or not o or not skill.activeEffect or (o.AverageHit or 0) <= 0 then
		return json.encode({ empty = true })
	end
	-- У атак оружием промежуточные числа лежат в отдельной таблице основной руки.
	local src = (type(o.MainHand) == "table" and o.MainHand.AverageHit and o.MainHand) or o
	local flags = skill.skillFlags or {}
	local cfg = (flags.weapon1Attack and skill.weapon1Cfg) or skill.skillCfg
	local modList = skill.skillModList

	local types, base, summed, stored, hit, main = {}, 0, 0, 0, 0, nil
	for _, t in ipairs(TYPES) do
		local s = src[t .. "StoredHitAvg"] or 0
		local b = ((src[t .. "MinBase"] or 0) + (src[t .. "MaxBase"] or 0)) / 2
		if s > 0 or b > 0 then
			local row = {
				kind = t, base = b, base_min = src[t .. "MinBase"] or 0, base_max = src[t .. "MaxBase"] or 0,
				summed = ((src[t .. "SummedMinBase"] or 0) + (src[t .. "SummedMaxBase"] or 0)) / 2,
				stored = s, hit = src[t .. "HitAverage"] or 0, enemy_mult = src[t .. "EffMult"] or 1,
			}
			types[#types + 1] = row
			base, summed, stored, hit = base + row.base, summed + row.summed, stored + row.stored, hit + row.hit
			if not main or row.stored > main.stored then main = row end
		end
	end
	if not main or summed <= 0 or stored <= 0 or hit <= 0 then return json.encode({ empty = true }) end

	local names = { "Damage", main.kind .. "Damage" }
	if ELEMENTAL[main.kind] then names[#names + 1] = "ElementalDamage" end
	local inc = modList:Sum("INC", cfg, unpack(names))
	local more = modList:More(cfg, unpack(names))

	local d = {
		skill = skill.activeEffect.grantedEffect.name,
		level = skill.activeEffect.level or 0,
		main_type = main.kind,
		types = types,
		base = base, summed = summed, stored = stored, hit = hit,
		inc = inc, more = more,
		enemy_resist = (1 - (main.enemy_mult or 1)) * 100,
		crit_chance = src.CritChance or o.CritChance or 0,
		crit_multiplier = src.CritMultiplier or o.CritMultiplier or 1,
		crit_effect = src.CritEffect or o.CritEffect or 1,
		hit_chance = src.HitChance or o.HitChance or 100,
		average_hit = src.AverageHit or o.AverageHit,
		average_damage = src.AverageDamage or o.AverageDamage or src.AverageHit,
		speed = src.Speed or o.Speed or 0,
		total_dps = o.TotalDPS or 0,
		combined_dps = math.max(o.CombinedDPS or 0, o.TotalDPS or 0),
		attack = flags.attack and true or false,
		sources = {
			inc = sources(modList, cfg, "INC", names),
			more = sources(modList, cfg, "MORE", names),
			speed = sources(modList, cfg, "INC", { "Speed" }),
			crit = sources(modList, cfg, "INC", { "CritChance" }),
		},
	}
	return json.encode(d)
end
