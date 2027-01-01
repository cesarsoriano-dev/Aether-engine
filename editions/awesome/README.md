# Aether-Awesome Edition (Lua-Native `beautiful` Bridge)

Aether-Awesome respects AwesomeWM's Lua `wibox` + `beautiful` architecture: your `~/.config/awesome/rc.lua` stays untouched while `aetherd` atomically generates an injection-safe `aether_theme.lua` table and emits a fixed safe `awesome.emit_signal('aether::theme_updated')` reload signal via `awesome-client`.

## Non-Destructive Integration

Paste the snippet from [`systemd/awesome-aether-rc-snippet.lua`](../../systemd/awesome-aether-rc-snippet.lua) into `~/.config/awesome/rc.lua`.

Alongside `aether_theme.lua`, Aether synchronizes wallpapers, XCursor, `.Xresources`, `rofi`, and app palettes automatically.
