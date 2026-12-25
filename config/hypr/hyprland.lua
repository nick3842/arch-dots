local home = os.getenv('HOME')
local path = os.getenv('PATH') or '/usr/bin'
local bin = home .. '/.local/bin'
if not (':' .. path .. ':'):find(':' .. bin .. ':', 1, true) then
    hl.env('PATH', bin .. ':' .. path)
end
hl.env('XCURSOR_SIZE', '24')
hl.env('HYPRCURSOR_SIZE', '24')
-- Settings writes numeric key=value pairs, never executable Lua.
local config = os.getenv('XDG_CONFIG_HOME')
if not config or config == '' then config = home .. '/.config' end
local prefs = {}
local file = io.open(config .. '/hypr/preferences.conf', 'r')
if file then
    for line in file:lines() do
        local key, value = line:match('^([a-z_]+)=([0-9.]+)$')
        if key then prefs[key] = tonumber(value) end
    end
    file:close()
end
local function number(key, default, low, high)
    local value = prefs[key]
    if value and value >= low and value <= high and (key == 'scroll_factor' or value % 1 == 0) then
        return value
    end
    return default
end
hl.monitor({ output = '', mode = 'preferred', position = 'auto', scale = 2 })
local runtime = os.getenv('XDG_RUNTIME_DIR')
local mode = 'preferred'
local power = runtime and io.open(runtime .. '/desktop-power-mode', 'r')
if power then
    local hz = power:read('*l')
    power:close()
    if hz == '60' or hz == '120' then mode = '3456x2234@' .. hz end
end
hl.monitor({ output = 'eDP-1', mode = mode, position = 'auto', scale = number('scale', 2, 1, 2) })

-- Read the same generated rgb values as hyprlock, without executing theme code.
local colors = {}
for line in io.lines(home .. '/.local/state/themes/current/hyprlock.conf') do
    local name, value = line:match('^%$theme_(%w+) = (rgb%(%x+%))$')
    if name then colors[name] = value end
end
hl.config({
    general = {
        gaps_in = number('gaps_in', 6, 0, 50), gaps_out = number('gaps_out', 12, 0, 50),
        border_size = 2, resize_on_border = true,
        col = { active_border = colors.accent, inactive_border = colors.muted },
    },
    misc = { disable_hyprland_logo = true, background_color = colors.bg },
    decoration = {
        rounding = number('rounding', 14, 0, 50),
        shadow = { enabled = true, range = 22, render_power = 3, color = 0x66040b16 },
        blur = { enabled = true, size = 4, passes = 2 },
    },
    dwindle = { preserve_split = true },
    animations = { enabled = prefs.animations ~= 0 },
    input = {
        kb_layout = 'us', kb_options = prefs.caps_ctrl ~= 0 and 'ctrl:nocaps' or '',
        repeat_delay = number('repeat_delay', 250, 100, 1000),
        repeat_rate = number('repeat_rate', 40, 1, 100),
        touchpad = {
            natural_scroll = prefs.natural_scroll ~= 0, tap_to_click = prefs.tap_to_click ~= 0,
            scroll_factor = number('scroll_factor', 0.6, 0.1, 3),
        },
    },
})
hl.curve('reveal', { type = 'bezier', points = {{0.32, 0}, {0.18, 1}} })
hl.curve('settle', { type = 'bezier', points = {{0.22, 0.65}, {0.25, 1}} })
local function animate(leaf, speed, curve, style)
    hl.animation({ leaf = leaf, enabled = true, speed = speed, bezier = curve, style = style })
end
animate('monitorAdded', 4, 'reveal')
animate('windowsIn', 2.8, 'settle', 'popin 96%')
animate('windowsOut', 1.8, 'settle', 'popin 98%')
animate('windowsMove', 2.8, 'settle')
animate('fade', 2.2, 'reveal')
animate('fadeOut', 1.8, 'reveal')
animate('layers', 2.5, 'reveal', 'fade')
animate('workspaces', 3.2, 'reveal', 'slidefade 12%')
hl.gesture({ fingers = 3, direction = 'horizontal', action = 'workspace' })
hl.on('hyprland.start', function()
    hl.exec_cmd([[systemctl --user import-environment WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE && {
        systemctl --user start hyprpolkitagent hypridle desktop-clipboard mako
        if [ -f "${XDG_CONFIG_HOME:-$HOME/.config}/desktop-power.json" ]; then systemctl --user restart desktop-power.timer; fi
        desktop-startup
    }]])
    hl.exec_cmd('gnome-keyring-daemon --start --components=secrets')
    hl.exec_cmd('waybar')
    hl.exec_cmd('hyprpaper')
end)

hl.window_rule({
    name = 'notification-center',
    match = { class = '^org[.]archdots[.]Settings$', title = '^Notification Center$' },
    float = true, move = 'monitor_w-window_w-14 60', border_size = 1,
})

hl.window_rule({
    name = 'control-center',
    match = { class = '^org[.]archdots[.]Control$' },
    float = true, move = 'monitor_w-window_w-14 60', border_size = 1,
})
hl.window_rule({
    name = 'spotlight',
    match = { class = '^org[.]archdots[.](Spotlight|Clipboard|Overview|Preview)$' },
    float = true, center = true, border_size = 1,
})

local d = hl.dsp
local remaps = {}
local overrides = io.open(config .. '/hypr/shortcuts.conf', 'r')
if overrides then
    for line in overrides:lines() do
        local from, to = line:match('^([^=]+)=([%w_ +%-]+)$')
        if from then remaps[from] = to end
    end
    overrides:close()
end
local catalog = runtime and io.open(runtime .. '/arch-shortcuts.tsv', 'w')
local function bind(key, description, action)
    key = tostring(key)
    if catalog then catalog:write(key, '\t', description, '\n') end
    hl.bind('SUPER + ' .. (remaps[key] or key), action, { description = description })
end
bind('Return', 'Open a new terminal window', function()
    local tern = hl.get_window('class:^so[.]stencil[.]tern$')
    if tern then
        -- A second CLI launch can open a tab. Use Tern's New Window action.
        hl.dispatch(d.send_shortcut({ mods = 'CTRL SHIFT', key = 'n', window = tern }))
    else
        hl.exec_cmd('if command -v tern >/dev/null; then exec tern; else exec foot; fi')
    end
end)
bind('SHIFT + Return', 'Open Foot terminal', d.exec_cmd('foot'))
bind('Space', 'Toggle Spotlight', d.exec_cmd('arch-spotlight'))
bind('O', 'Show window overview', d.exec_cmd('arch-overview'))
bind('C', 'Toggle Control Center', d.exec_cmd('arch-control'))
bind('A', 'Open Calendar', d.exec_cmd('arch-calendar'))
bind('SHIFT + V', 'Open clipboard history', d.exec_cmd('desktop-menu clipboard'))
bind('SHIFT + C', 'Pick a color', d.exec_cmd('hyprpicker -a -n'))
bind('SHIFT + A', 'Annotate a screenshot', d.exec_cmd('desktop-menu annotate'))
bind('comma', 'Open settings', d.exec_cmd('desktop-menu settings'))
bind('N', 'Toggle notification center', d.exec_cmd('desktop-menu notifications'))
bind('Escape', 'Open power menu', d.exec_cmd('desktop-menu power'))
bind('T', 'Choose a theme', d.exec_cmd('theme-picker'))
-- A temporary workspace leaves tiling, fullscreen and focus history intact.
function toggle_desktop()
    local current = hl.get_active_workspace()
    if current.name:match('^desktop%d+$') then
        hl.dispatch(d.focus({ workspace = 'previous' }))
        return
    end
    local i = 1
    while hl.get_workspace('name:desktop' .. i) do i = i + 1 end
    hl.dispatch(d.focus({ workspace = 'name:desktop' .. i }))
end
bind('D', 'Show or hide the desktop', toggle_desktop)
bind('B', 'Open Chromium', d.exec_cmd('chromium'))
bind('E', 'Browse files', d.exec_cmd('if command -v thunar >/dev/null; then exec thunar; else exec foot nvim "$HOME"; fi'))
bind('Q', 'Close window', d.window.close())
bind('F', 'Toggle maximized window', d.window.fullscreen({ action = 'toggle', mode = 'maximized' }))
bind('V', 'Toggle floating window', d.window.float({ action = 'toggle' }))
bind('SHIFT + L', 'Lock screen', d.exec_cmd('pidof hyprlock || hyprlock'))
bind('SHIFT + E', 'Log out', d.exit())
bind('SHIFT + S', 'Copy a screen region', d.exec_cmd('area=$(slurp) && grim -g "$area" - | wl-copy --type image/png'))
for _, pair in ipairs({{'H','left'}, {'J','down'}, {'K','up'}, {'L','right'}}) do
    local key, direction = pair[1], pair[2]
    bind(key, 'Focus window ' .. direction, d.focus({ direction = direction }))
    bind(direction, 'Focus window ' .. direction, d.focus({ direction = direction }))
    bind('SHIFT + ' .. direction, 'Move window ' .. direction, d.window.move({ direction = direction }))
end
for i = 1, 10 do
    bind(i % 10, 'Switch to workspace ' .. i, d.focus({ workspace = i }))
    bind('SHIFT + ' .. (i % 10), 'Move window to workspace ' .. i, d.window.move({ workspace = i }))
end
if catalog then catalog:close() end
hl.bind('SUPER + mouse:272', d.window.drag(), { mouse = true, description = 'Drag window' })
hl.bind('SUPER + mouse:273', d.window.resize(), { mouse = true, description = 'Resize window' })

local function hardware(key, command, repeatable)
    local device = key:match('^AudioMic') and 'mic'
        or (key:match('Volume$') or key == 'AudioMute') and 'volume'
        or key:match('^MonBrightness') and 'display'
        or key:match('^KbdBrightness') and 'keyboard'
    if device then command = command .. ' && arch-slint --osd ' .. device end
    hl.bind('XF86' .. key, d.exec_cmd(command), { locked = true, repeating = repeatable or false })
end
hardware('AudioRaiseVolume', 'wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+', true)
hardware('AudioLowerVolume', 'wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-', true)
hardware('AudioMute', 'wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle')
hardware('AudioMicMute', 'wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle')
hardware('MonBrightnessUp', 'brightnessctl -e4 -n2 set 5%+', true)
hardware('MonBrightnessDown', 'brightnessctl -e4 -n2 set 5%-', true)
hardware('KbdBrightnessUp', 'brightnessctl -d kbd_backlight set 10%+', true)
hardware('KbdBrightnessDown', 'brightnessctl -d kbd_backlight set 10%-', true)
hardware('AudioPlay', 'playerctl play-pause')
hardware('AudioPause', 'playerctl play-pause')
hardware('AudioNext', 'playerctl next')
hardware('AudioPrev', 'playerctl previous')
