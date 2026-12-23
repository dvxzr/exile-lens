-- Условия боя: настройки расчёта, которые PoB считает относящимися к этому билду,
-- их изменение и что даст каждый переключатель.
local json = require "dkjson"
local lens = __lensTree
local varList = require("Modules.ConfigOptions")

local function plain(text)
	return (tostring(text or ""):gsub("%^x%x%x%x%x%x%x", ""):gsub("%^%d", ""))
end

local function inputs()
	local tab = build.configTab
	local set = tab.configSets[tab.activeConfigSetId]
	return set.input, set.placeholder
end

local function shown(var)
	local control = build.configTab.varControls[var]
	if not control then return false end
	local ok, result = pcall(function() return control:IsShown() end)
	return ok and result and true or false
end

local function apply()
	build.configTab:UpdateControls()
	build.configTab:BuildModList()
	build.buildFlag = true
	runCallback("OnFrame")
end

function lens.config()
	local effects = lens.config_effects()
	local input, placeholder = inputs()
	local options, section, total = {}, "", 0
	for _, v in ipairs(varList) do
		if v.section then
			section = v.section
		elseif v.var and v.label and v.type ~= "text" then
			total = total + 1
			if shown(v.var) then
				local o = { var = v.var, section = section, label = plain(v.label), kind = v.type, value = input[v.var], placeholder = placeholder[v.var] }
				if v.type == "list" and type(v.list) == "table" then
					o.choices = {}
					for _, e in ipairs(v.list) do
						o.choices[#o.choices + 1] = { label = plain(e.label), value = e.val }
					end
				end
				o.effect = effects[v.var]
				options[#options + 1] = o
			end
		end
	end
	return json.encode({ options = options, total = total })
end

-- Значение приходит как JSON: true, false, число, строка или null для сброса.
function lens.config_set(var, valueJson)
	local known = false
	for _, v in ipairs(varList) do
		if v.var == var then known = true break end
	end
	if not known then return false end
	local input = inputs()
	local value = json.decode(valueJson)
	if value == json.null then value = nil end
	input[var] = value
	build.configTab:AddUndoState()
	apply()
	return true
end

-- Что изменит каждый переключатель, если его нажать. Билд после расчёта остаётся прежним.
function lens.config_effects()
	local input = inputs()
	local base = {}
	for k, v in pairs(build.calcsTab.mainOutput) do base[k] = v end
	local effects = {}
	for _, v in ipairs(varList) do
		if v.var and v.type == "check" and shown(v.var) then
			local before = input[v.var]
			input[v.var] = not before
			apply()
			local changes = lens.diff(base, build.calcsTab.mainOutput)
			if #changes > 0 then effects[v.var] = changes end
			input[v.var] = before
		end
	end
	apply()
	return effects
end
