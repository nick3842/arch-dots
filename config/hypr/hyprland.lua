local home = os.getenv('HOME')
local path = os.getenv('PATH') or '/usr/bin'
local bin = home .. '/.local/bin'
if not (':' .. path .. ':'):find(':' .. bin .. ':', 1, true) then
    hl.env('PATH', bin .. ':' .. path)
end
hl.env('XCURSOR_SIZE', '24')
hl.env('HYPRCURSOR_SIZE', '24')
hl.monitor({ output = '', mode = 'preferred', position = 'auto', scale = 2 })

-- Read the same generated rgb values as hyprlock, without executing theme code.
local colors = {}
for line in io.lines(home .. '/.local/state/themes/current/hyprlock.conf') do
    local name, value = line:match('^%$theme_(%w+) = (rgb%(%x+%))$')
    if name then colors[name] = value end
end
hl.config({
    general = {
        gaps_in = 6, gaps_out = 12, border_size = 2, resize_on_border = true,
        col = { active_border = colors.accent, inactive_border = colors.muted },
    },
    misc = { disable_hyprland_logo = true, background_color = colors.bg },
    decoration = {
        rounding = 14,
        shadow = { enabled = true, range = 22, render_power = 3, color = 0x66040b16 },
        blur = { enabled = true, size = 4, passes = 2 },
    },
    dwindle = { preserve_split = true },
    input = {
        kb_layout = 'us', kb_options = 'ctrl:nocaps',
        repeat_delay = 250, repeat_rate = 40,
        touchpad = {
            natural_scroll = true, tap_to_click = true, scroll_factor = 0.6,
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
    hl.exec_cmd('systemctl --user import-environment WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE && systemctl --user start hyprpolkitagent hypridle desktop-clipboard')
    hl.exec_cmd('gnome-keyring-daemon --start --components=secrets')
    hl.exec_cmd('waybar')
    hl.exec_cmd('mako')
    hl.exec_cmd('hyprpaper')
end)

local d = hl.dsp
local function bind(key, action)
    hl.bind('SUPER + ' .. key, action)
end
bind('Return', d.exec_cmd('if command -v tern >/dev/null; then exec tern; else exec foot; fi'))
bind('SHIFT + Return', d.exec_cmd('foot'))
bind('Space', d.exec_cmd('rofi -show drun'))
bind('SHIFT + V', d.exec_cmd('desktop-menu clipboard'))
bind('SHIFT + C', d.exec_cmd('hyprpicker -a -n'))
bind('SHIFT + A', d.exec_cmd('desktop-menu annotate'))
bind('comma', d.exec_cmd('desktop-menu settings'))
bind('Escape', d.exec_cmd('desktop-menu power'))
bind('T', d.exec_cmd('theme-picker'))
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
bind('D', toggle_desktop)
bind('B', d.exec_cmd('chromium'))
bind('E', d.exec_cmd('if command -v thunar >/dev/null; then exec thunar; else exec foot nvim "$HOME"; fi'))
bind('Q', d.window.close())
bind('F', d.window.fullscreen({ action = 'toggle', mode = 'maximized' }))
bind('V', d.window.float({ action = 'toggle' }))
bind('SHIFT + L', d.exec_cmd('pidof hyprlock || hyprlock'))
bind('SHIFT + E', d.exit())
bind('SHIFT + S', d.exec_cmd('area=$(slurp) && grim -g "$area" - | wl-copy --type image/png'))
for _, pair in ipairs({{'H','left'}, {'J','down'}, {'K','up'}, {'L','right'}}) do
    local key, direction = pair[1], pair[2]
    bind(key, d.focus({ direction = direction }))
    bind(direction, d.focus({ direction = direction }))
    bind('SHIFT + ' .. direction, d.window.move({ direction = direction }))
end
for i = 1, 10 do
    bind(i % 10, d.focus({ workspace = i }))
    bind('SHIFT + ' .. (i % 10), d.window.move({ workspace = i }))
end
hl.bind('SUPER + mouse:272', d.window.drag(), { mouse = true })
hl.bind('SUPER + mouse:273', d.window.resize(), { mouse = true })

local function hardware(key, command, repeatable)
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
