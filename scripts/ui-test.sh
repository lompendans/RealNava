#!/bin/bash
# Headless UI test for nava-shell: runs it inside a headless sway session and
# screenshots each panel. Usage (inside the nava-uitest image):
#   ui-test.sh <nava-shell binary> <wallpaper.png> <out dir> [step...]
# Steps: desktop cc launcher launcher-term overview settings
set -u
BIN=$1; WP=$2; OUT=$3; shift 3
STEPS=${*:-desktop cc launcher launcher-term overview settings}
mkdir -p "$OUT" /usr/share/backgrounds/nava
cp "$WP" /usr/share/backgrounds/nava/default.png
install -m755 "$BIN" /usr/local/bin/nava-shell
# A status tool that never returns, like bluetoothctl with no adapter.
# The shell must stay responsive anyway.
printf '#!/bin/sh\nsleep 60\n' > /usr/local/bin/wpctl; chmod +x /usr/local/bin/wpctl
# A few apps for the command bar to find.
mkdir -p /usr/share/applications
for app in "Terminal:utilities-terminal" "Files:system-file-manager" "Editor:accessories-text-editor" "Settings:preferences-system" "Browser:web-browser" "Calendar:office-calendar"; do
    n=${app%%:*}; i=${app##*:}
    printf '[Desktop Entry]\nType=Application\nName=%s\nExec=true\nIcon=%s\n' "$n" "$i" > "/usr/share/applications/test.$n.desktop"
done

export XDG_RUNTIME_DIR=/tmp/xdg; mkdir -p -m700 $XDG_RUNTIME_DIR
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
export GSK_RENDERER=cairo NAVA_NO_GREETER=1 GTK_A11Y=none
printf 'output HEADLESS-1 resolution 1920x1080\ndefault_border none\n' > /tmp/sway.conf
sway -c /tmp/sway.conf >/tmp/sway.log 2>&1 &
for i in $(seq 50); do ls $XDG_RUNTIME_DIR/wayland-* >/dev/null 2>&1 && break; sleep 0.2; done
export WAYLAND_DISPLAY=$(basename $(ls $XDG_RUNTIME_DIR/wayland-* | grep -v lock | head -1))

nava-shell >"$OUT/shell.log" 2>&1 &
SHELL_PID=$!
sleep 4
shot() { grim "$OUT/$1.png"; echo "shot $1"; }
alive() { kill -0 $SHELL_PID 2>/dev/null || { echo "nava-shell DIED"; tail -20 "$OUT/shell.log"; exit 1; }; }

for s in $STEPS; do
    case $s in
        desktop)      shot desktop ;;
        cc)           timeout 5 nava-shell msg cc; echo "msg rc=$?"; sleep 1.5; alive; shot cc; nava-shell msg cc; sleep 0.8 ;;
        cc-pull)      nava-shell msg "cc-peek 45"; sleep 1; alive; shot cc-pull45
                      nava-shell msg "cc-peek 80"; sleep 1; shot cc-pull80; nava-shell msg cc; sleep 0.8 ;;
        launcher)     nava-shell msg launcher; sleep 1.5; alive; shot launcher ;;
        launcher-term) wtype term 2>/dev/null || true; sleep 1; shot launcher-term; nava-shell msg launcher; sleep 0.5 ;;
        overview)     nava-shell msg overview; sleep 1.5; alive; shot overview; nava-shell msg overview; sleep 0.5 ;;
        settings)     (nava-shell settings >"$OUT/settings.log" 2>&1 &); sleep 3; shot settings ;;
    esac
done
alive
echo "--- shell log"; grep -v -i 'a11y\|accessib' "$OUT/shell.log" | tail -15
