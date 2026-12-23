-- Запуск Path of Building без окна. Повторяет src/HeadlessWrapper.lua из PoB (MIT),
-- но сжатие, время и папка пользователя приходят из Rust, а ошибка запуска
-- возвращается наружу и не ждёт ввода с клавиатуры.
package.path = "../runtime/lua/?.lua;../runtime/lua/?/init.lua;" .. package.path
arg = arg or {}

-- В оригинале это модуль на C. Движку он нужен только для разделителей в числах,
-- там хватает обычных строковых функций.
package.preload["lua-utf8"] = function()
	local t = {}
	for k, v in pairs(string) do t[k] = v end
	t.next = function(s, i, step) local n = (i or 0) + (step or 1); if n >= 1 and n <= #s then return n end end
	return t
end

dofile("_SimpleGraphic.def.lua")

function GetVirtualScreenSize() return 1920, 1080 end
Inflate = __lens.inflate
Deflate = __lens.deflate
GetTime = __lens.time
function GetUserPath() return __lens.user end

__callbackTable__ = {}
function runCallback(name, ...)
	if __callbackTable__[name] then
		return __callbackTable__[name](...)
	elseif __mainObject__ and __mainObject__[name] then
		return __mainObject__[name](__mainObject__, ...)
	end
end

local l_require = require
function require(name)
	if name == "lcurl.safe" then return end -- сеть движку расчёта не нужна
	return l_require(name)
end

-- Launch.lua начинается со строки "#@ SimpleGraphic". Эта сборка LuaJIT пропускает только "#!",
-- поэтому первую строку превращаем в комментарий. Номера строк в ошибках остаются верными.
do
	local f = assert(io.open("Launch.lua", "rb"))
	local text = f:read("*a")
	f:close()
	if text:sub(1, 1) == "#" then text = "--" .. text end
	assert(loadstring(text, "@Launch.lua"))()
end
runCallback("OnInit")
runCallback("OnFrame")
if __mainObject__.promptMsg then error(__mainObject__.promptMsg, 0) end

build = __mainObject__.main.modes["BUILD"]

function newBuild()
	if GlobalCache and GlobalCache.cachedData then wipeGlobalCache() end
	__mainObject__.main:SetMode("BUILD", false, "Новый билд")
	runCallback("OnFrame")
end
function loadBuildFromXML(xmlText, name)
	__mainObject__.main:SetMode("BUILD", false, name or "", xmlText)
	runCallback("OnFrame")
end
