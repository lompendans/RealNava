-- Nava OS 1.0 — compositor configuration (Hyprland, Lua config)
-- "Calm by default. Glass by design."

------------------------------------------------------------------ monitors
-- Real hardware picks its own scale; VMs report fake physical sizes, so use 1x there.
hl.monitor({ output = "", mode = "preferred", position = "auto",
             scale = (os.getenv("NAVA_VIRT") == "1") and "1" or "auto" })

------------------------------------------------------------------ environment
hl.env("XCURSOR_THEME", "Bibata-Modern-Ice")
hl.env("XCURSOR_SIZE", "24")
hl.env("HYPRCURSOR_SIZE", "24")
hl.env("GTK_THEME", "")
hl.env("QT_QPA_PLATFORM", "wayland;xcb")
hl.env("MOZ_ENABLE_WAYLAND", "1")

------------------------------------------------------------------ autostart
hl.on("hyprland.start", function()
    hl.exec_cmd("nava-shell")
    hl.exec_cmd("mako")
    hl.exec_cmd("hypridle")
    hl.exec_cmd("sh -c 'systemctl --user start hyprpolkitagent 2>/dev/null || /usr/lib/x86_64-linux-gnu/hyprpolkitagent/hyprpolkitagent'")
    hl.exec_cmd("dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP HYPRLAND_INSTANCE_SIGNATURE")
end)

------------------------------------------------------------------ look & feel
local in_vm = os.getenv("NAVA_VM") == "1"

hl.config({
    general = {
        gaps_in  = 6,
        gaps_out = { top = 6, right = 14, bottom = 8, left = 14 },
        border_size = 1,
        col = {
            -- periwinkle → lilac edge on the focused window, a soft white rim otherwise
            active_border   = { colors = { "rgba(8fa0f5ee)", "rgba(c4b4f2ee)" }, angle = 45 },
            inactive_border = "rgba(ffffff80)",
        },
        resize_on_border = true,
        allow_tearing = false,
        layout = "master",
    },

    decoration = {
        rounding       = 16,
        rounding_power = 2.6, -- squircle corners
        active_opacity   = 1.0,
        inactive_opacity = 0.97,
        dim_inactive = false,

        shadow = {
            enabled      = true,
            range        = 28,
            render_power = 3,
            color        = 0x22505a8c,
        },

        -- Liquid glass: every translucent surface (panels, terminal, apps)
        -- blurs and brightens what's behind it.
        blur = {
            enabled    = not in_vm,
            size       = 9,
            passes     = 3,
            noise      = 0.012,
            contrast   = 0.92,
            brightness = 1.06,
            vibrancy   = 0.22,
            vibrancy_darkness = 0.1,
            popups     = true,
            new_optimizations = true,
            -- Hyprland 0.57 also ships refractive blur variants
            -- (decoration.blur.variant + decoration.blur.glass.*).
            -- Try them with:  hyprctl keyword decoration:blur:variant <n>
        },
    },

    animations = { enabled = true },

    master = {
        new_status = "slave",
        mfact = 0.52,
        new_on_top = false,
    },

    dwindle = { preserve_split = true },

    misc = {
        force_default_wallpaper = 0,
        disable_hyprland_logo   = true,
    },

    cursor = { no_hardware_cursors = in_vm },

    input = {
        kb_layout  = "us",
        follow_mouse = 1,
        sensitivity = 0,
        touchpad = {
            natural_scroll = true,
            tap_to_click = true,
        },
    },
})

-- Motion: one standard curve everywhere — cubic-bezier(.2, .8, .2, 1)
hl.curve("nava",     { type = "bezier", points = { {0.2, 0.8}, {0.2, 1} } })
hl.curve("navaOut",  { type = "bezier", points = { {0.4, 0},   {1, 1}   } })
hl.curve("fluid",    { type = "spring", mass = 1, stiffness = 260, damping = 26 })

hl.animation({ leaf = "global",        enabled = true, speed = 8,   bezier = "nava" })
hl.animation({ leaf = "windows",       enabled = true, speed = 4.5, spring = "fluid" })
hl.animation({ leaf = "windowsIn",     enabled = true, speed = 4,   spring = "fluid", style = "popin 90%" })
hl.animation({ leaf = "windowsOut",    enabled = true, speed = 2,   bezier = "navaOut", style = "popin 90%" })
hl.animation({ leaf = "windowsMove",   enabled = true, speed = 4.5, spring = "fluid" })
hl.animation({ leaf = "border",        enabled = true, speed = 6,   bezier = "nava" })
hl.animation({ leaf = "fade",          enabled = true, speed = 3,   bezier = "nava" })
hl.animation({ leaf = "layers",        enabled = true, speed = 3.5, bezier = "nava" })
hl.animation({ leaf = "layersIn",      enabled = true, speed = 3.5, bezier = "nava", style = "fade" })
hl.animation({ leaf = "layersOut",     enabled = true, speed = 2,   bezier = "navaOut", style = "fade" })
hl.animation({ leaf = "workspaces",    enabled = true, speed = 4.5, spring = "fluid", style = "slide" })

------------------------------------------------------------------ glass layers
-- nava-shell surfaces are transparent except for their glass panels;
-- ignore_alpha makes the blur follow the panels' rounded shapes.
hl.layer_rule({
    name = "nava-glass",
    match = { namespace = "^nava-(bar|dock|cc|launcher|overview)$" },
    blur = true,
    ignore_alpha = 0.08,
})
hl.layer_rule({
    -- the command bar drops in from the top on the Nava curve
    name = "nava-launcher-motion",
    match = { namespace = "^nava-launcher$" },
    animation = "slide top",
})
hl.layer_rule({
    -- the Control Center slides itself (it follows a pull-down drag)
    name = "nava-cc-own-motion",
    match = { namespace = "^nava-cc$" },
    no_anim = true,
})
hl.layer_rule({
    name = "nava-notifications",
    match = { namespace = "^notifications$" },
    blur = true,
    ignore_alpha = 0.08,
})

------------------------------------------------------------------ windows
hl.window_rule({
    name = "suppress-maximize",
    match = { class = ".*" },
    suppress_event = "maximize",
})
hl.window_rule({
    name = "installer-floats",
    match = { class = "^(calamares|io.calamares.calamares)$" },
    float = true,
    center = true,
})
hl.window_rule({
    name = "dialogs-float",
    match = { class = "^(pavucontrol|org.pulseaudio.pavucontrol|blueman-manager|nwg-displays)$" },
    float = true,
    size = "820 560",
    center = true,
})

------------------------------------------------------------------ gestures
hl.gesture({ fingers = 3, direction = "horizontal", action = "workspace" })

------------------------------------------------------------------ keyboard first
local mod = "SUPER"
local function sh(cmd) return hl.dsp.exec_cmd(cmd) end

hl.bind(mod .. " + SPACE",  sh("nava-shell msg launcher"))   -- command bar
hl.bind(mod .. " + A",      sh("nava-shell msg cc"))         -- control center
hl.bind(mod .. " + TAB",    sh("nava-shell msg overview"))   -- workspaces
hl.bind(mod .. " + RETURN", sh("foot"))
hl.bind(mod .. " + E",      sh("nautilus --new-window"))
hl.bind(mod .. " + COMMA",  sh("nava-shell settings"))
hl.bind(mod .. " + L",      sh("loginctl lock-session"))
hl.bind(mod .. " + Q",      hl.dsp.window.close())
hl.bind(mod .. " + F",      hl.dsp.window.fullscreen())
hl.bind(mod .. " + V",      hl.dsp.window.float({ action = "toggle" }))
hl.bind(mod .. " + SHIFT + E", sh("nava-shell msg quit; hyprctl dispatch 'hl.dsp.exit()'"))
hl.bind("Print",            sh("sh -c 'mkdir -p ~/Pictures && grim ~/Pictures/Screenshot-$(date +%F-%H%M%S).png'"))
hl.bind("SHIFT + Print",    sh("sh -c 'mkdir -p ~/Pictures && grim -g \"$(slurp)\" ~/Pictures/Screenshot-$(date +%F-%H%M%S).png'"))

hl.bind(mod .. " + left",  hl.dsp.focus({ direction = "left" }))
hl.bind(mod .. " + right", hl.dsp.focus({ direction = "right" }))
hl.bind(mod .. " + up",    hl.dsp.focus({ direction = "up" }))
hl.bind(mod .. " + down",  hl.dsp.focus({ direction = "down" }))

for i = 1, 9 do
    hl.bind(mod .. " + " .. i,         hl.dsp.focus({ workspace = i }))
    hl.bind(mod .. " + SHIFT + " .. i, hl.dsp.window.move({ workspace = i }))
end
hl.bind(mod .. " + mouse_down", hl.dsp.focus({ workspace = "e+1" }))
hl.bind(mod .. " + mouse_up",   hl.dsp.focus({ workspace = "e-1" }))

hl.bind(mod .. " + mouse:272", hl.dsp.window.drag(),   { mouse = true })
hl.bind(mod .. " + mouse:273", hl.dsp.window.resize(), { mouse = true })

hl.bind("XF86AudioRaiseVolume",  sh("wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+"), { locked = true, repeating = true })
hl.bind("XF86AudioLowerVolume",  sh("wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-"),      { locked = true, repeating = true })
hl.bind("XF86AudioMute",         sh("wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle"),     { locked = true })
hl.bind("XF86AudioMicMute",      sh("wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle"),   { locked = true })
hl.bind("XF86MonBrightnessUp",   sh("brightnessctl -q set 5%+"), { locked = true, repeating = true })
hl.bind("XF86MonBrightnessDown", sh("brightnessctl -q set 5%-"), { locked = true, repeating = true })

-- Personal overrides survive updates: ~/.config/hypr/user.lua
pcall(require, "user")
