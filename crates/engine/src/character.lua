-- Персонаж: классы игры, новый пустой билд, уровень и восхождение открытого билда.
local json = require "dkjson"
local lens = __lensTree

local function recalc()
	build.buildFlag = true
	runCallback("OnFrame")
end

-- Все классы с их восхождениями, по порядку номеров.
function lens.classes()
	local list = {}
	for id, class in pairs(build.spec.tree.classes) do
		local ascendancies = {}
		for ascendId, ascend in pairs(class.classes or {}) do
			if ascendId ~= 0 and ascend.name then ascendancies[#ascendancies + 1] = { id = ascendId, name = ascend.name } end
		end
		table.sort(ascendancies, function(a, b) return a.id < b.id end)
		list[#list + 1] = { id = id, name = class.name, ascendancies = ascendancies }
	end
	table.sort(list, function(a, b) return a.id < b.id end)
	return json.encode({ classes = list, class_id = build.spec.curClassId or 0, ascend_id = build.spec.curAscendClassId or 0,
		level = build.characterLevel or 1 })
end

local function set_level(level)
	build.characterLevel = math.max(1, math.min(100, math.floor(level)))
	build.characterLevelAutoMode = false
	if build.controls and build.controls.characterLevel then build.controls.characterLevel:SetText(build.characterLevel) end
end

-- Пустой билд выбранного класса: без вещей, умений и узлов дерева.
function lens.new_character(classId, ascendId, level)
	newBuild()
	local class = build.spec.tree.classes[classId]
	if not class then return false end
	build.spec:SelectClass(classId)
	if ascendId ~= 0 and class.classes[ascendId] then build.spec:SelectAscendClass(ascendId) end
	set_level(level)
	build.spec:AddUndoState()
	recalc()
	return true
end

-- Меняет восхождение и уровень открытого билда. Узлы прежнего восхождения при смене снимаются.
function lens.set_character(ascendId, level)
	local spec = build.spec
	local changed = false
	if (spec.curAscendClassId or 0) ~= ascendId and (ascendId == 0 or spec.curClass.classes[ascendId]) then
		spec:SelectAscendClass(ascendId)
		spec:AddUndoState()
		changed = true
	end
	local before = build.characterLevel
	set_level(level)
	if build.characterLevel ~= before then changed = true end
	if changed then recalc() end
	return changed
end

return lens
