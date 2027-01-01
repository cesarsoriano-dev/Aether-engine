local beautiful = require("beautiful")
local state_home = os.getenv("XDG_STATE_HOME") or (os.getenv("HOME") .. "/.local/state")
local aether_theme_path = state_home .. "/aether/generated/awesome/aether_theme.lua"

local ok, aether_theme = pcall(dofile, aether_theme_path)
if ok and type(aether_theme) == "table" then
    beautiful.init(aether_theme)
end

awesome.connect_signal("aether::theme_updated", function()
    local reload_ok, updated = pcall(dofile, aether_theme_path)
    if reload_ok and type(updated) == "table" then
        beautiful.init(updated)
    end
end)
