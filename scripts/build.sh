#!/bin/bash
# Build Nava OS inside the nava-build container (see Dockerfile.build).
#
#   scripts/build.sh            everything: binaries, art, repo, ISO (clean chroot)
#   scripts/build.sh quick      reuse the existing chroot: push files + art, rebuild ISO only
#   scripts/build.sh stage      everything except running live-build
#
# Source is read from /src; work happens in /work (a container volume);
# the finished ISO is copied to /src/out/.
set -euo pipefail

SRC=/src
WORK=${WORK:-/work}
LB=$WORK/lb
ART=$WORK/art
STAGE=$WORK/pkgs
REPO=$WORK/repo
INC=$LB/config/includes.chroot
mode=${1:-all}

say() { printf '\n\033[38;2;123;140;240m==>\033[0m \033[1m%s\033[0m\n' "$*"; }

# ------------------------------------------------------------------ iso: live-build only
# Used by build.ps1: "stage" runs unprivileged (compile, art, repo, config),
# then "iso" runs privileged and only drives live-build.
if [ "$mode" = "iso" ]; then
    [ -d "$LB/config" ] || { echo "Nothing staged; run 'build.sh stage' first." >&2; exit 1; }
    say "Building the ISO with live-build (this takes a while)"
    cd "$LB"
    lb clean >/dev/null 2>&1 || true
    rm -f "$LB"/*.iso
    lb config
    lb build 2>&1 | tee "$WORK/lb-build.log"
    if grep -q '^E: ' "$WORK/lb-build.log"; then
        echo "live-build reported errors:" >&2; grep '^E: ' "$WORK/lb-build.log" >&2; exit 1
    fi
    iso=$(ls -1 "$LB"/*.iso 2>/dev/null | head -n1 || true)
    [ -n "$iso" ] || { echo "live-build did not produce an ISO" >&2; exit 1; }
    mkdir -p "$SRC/out" && cp "$iso" "$SRC/out/"
    (cd "$SRC/out" && sha256sum "$(basename "$iso")" > "$(basename "$iso").sha256")
    say "Done: out/$(basename "$iso")"
    exit 0
fi

# "quick-iso" (privileged) skips straight to section 5; build.ps1 runs
# "stage" (unprivileged) right before it.
if [ "$mode" != "quick-iso" ]; then

# ------------------------------------------------------------------ 1. Rust
say "Compiling navapkg and nava-shell"
export CARGO_TARGET_DIR=$WORK/target
(cd "$SRC" && cargo build --release && cargo test --release -p navapkg --quiet)
NAVAPKG=$CARGO_TARGET_DIR/release/navapkg
SHELLBIN=$CARGO_TARGET_DIR/release/nava-shell

# ------------------------------------------------------------------ 2. Art
say "Rendering artwork"
rm -rf "$ART" && mkdir -p "$ART"
cp "$SRC"/assets/*.svg "$SRC"/assets/wallpaper* "$ART/"
cd "$ART"
# Wallpaper: the high-resolution original when present, otherwise the vector redraw at 4K.
if [ -f wallpaper-hd.webp ]; then
    magick wallpaper-hd.webp -filter Lanczos -resize 2560x1440^ -gravity center -extent 2560x1440 \
        -alpha off -depth 8 PNG24:default.png
else
    rsvg-convert -w 3840 -h 2160 wallpaper.svg -o wp.png
    magick wp.png -alpha off -depth 8 PNG24:default.png
fi
magick default.png -resize 1920x1080 -depth 8 PNG24:background-1080.png
# Smooth Inter font for the GRUB menu
grub-mkfont -s 26 -n "Nava" -o nava-26.pf2 /usr/share/fonts/opentype/inter/Inter-Medium.otf 2>/dev/null \
    || grub-mkfont -s 26 -n "Nava" -o nava-26.pf2 "$(fc-match -f '%{file}' 'Inter:medium')"
rsvg-convert -w 512 logo.svg -o logo-512.png
rsvg-convert -w 128 logo.svg -o logo-128.png
rsvg-convert -w 1800 mark.svg -o mark.png          # logo + wordmark + tagline (2x)
rsvg-convert -w 44 lock.svg -o lock.png
magick -size 160x3 xc:'rgba(255,255,255,0.55)' track.png
magick -size 160x3 xc:'#6f86ee' fill.png
# Boot menu splash (BIOS + UEFI), 640x480
# GRUB/isolinux only read 8-bit PNGs; the mark sits above the menu (which starts at 52%).
magick default.png -resize 640x480^ -gravity center -extent 640x480 \
    \( mark.png -resize 300x \) -gravity north -geometry +0+36 -composite \
    -alpha off -depth 8 PNG24:nava-splash.png
# Installer
magick default.png -resize 1280x720^ -gravity center -extent 1280x720 \
    \( mark.png -resize 640x \) -gravity center -composite slide1.png
rsvg-convert -w 1280 slogan.svg -o slogan.png
magick default.png -resize 1280x720^ -gravity center -extent 1280x720 slogan.png -composite slide2.png
magick mark.png -resize 600x welcome.png
magick mark.png -resize 900x plymouth-mark.png
# GRUB selection highlight: rounded white glass, cut into 9-slice pixmaps
magick -size 48x48 xc:none -fill 'rgba(255,255,255,0.78)' -draw 'roundrectangle 0,0 47,47 14,14' -depth 8 sel.png
magick sel.png -crop 14x14+0+0   PNG32:sel_nw.png; magick sel.png -crop 14x14+34+0  PNG32:sel_ne.png
magick sel.png -crop 14x14+0+34  PNG32:sel_sw.png; magick sel.png -crop 14x14+34+34 PNG32:sel_se.png
magick sel.png -crop 20x14+14+0  PNG32:sel_n.png;  magick sel.png -crop 20x14+14+34 PNG32:sel_s.png
magick sel.png -crop 14x20+0+14  PNG32:sel_w.png;  magick sel.png -crop 14x20+34+14 PNG32:sel_e.png
magick sel.png -crop 20x20+14+14 PNG32:sel_c.png
# UEFI boot menu: full-HD splash (menu sits below the mark)
magick default.png -resize 1920x1080 \( mark.png -resize 760x \) -gravity north -geometry +0+110 -composite \
    -alpha off -depth 8 PNG24:grub-splash.png
# nava-wallpapers package: tonal variations of the default
magick default.png -modulate 100,105,92  dawn.png
magick default.png -modulate 96,110,112  dusk.png
magick default.png -modulate 104,55,100  mist.png
magick default.png -modulate 100,125,86  bloom.png

# ------------------------------------------------------------------ 3. navapkg repo
say "Building the nava-core package repository"
rm -rf "$STAGE" "$REPO" && mkdir -p "$STAGE" "$REPO"
cp -r "$SRC"/packages/. "$STAGE/"
mkdir -p "$STAGE/nava-wallpapers/root/usr/share/backgrounds/nava"   # empty in git
cp "$ART"/{dawn,dusk,mist,bloom}.png "$STAGE/nava-wallpapers/root/usr/share/backgrounds/nava/"
# Normalise permissions (sources may come from a Windows checkout).
find "$STAGE" -type d -exec chmod 755 {} +
find "$STAGE" -type f -exec chmod 644 {} +
find "$STAGE" -path '*/usr/bin/*' -type f -exec chmod 755 {} +
for p in "$STAGE"/*/; do
    "$NAVAPKG" build "$p" -o "$REPO"
done
"$NAVAPKG" index "$REPO"

# ------------------------------------------------------------------ 4. Stage live-build tree
say "Staging live-build configuration"
if [ "$mode" = "quick" ] && [ ! -d "$LB/chroot/usr" ]; then
    echo "No existing chroot to reuse; run a full build first." >&2
    exit 1
fi
if [ -d "$LB" ]; then
    if [ "$mode" = "all" ]; then
        # Full clean (keeps the package cache) so config/hook changes reach the chroot.
        (cd "$LB" && lb clean >/dev/null 2>&1 || true)
    fi
    rm -rf "$LB/config"
fi
mkdir -p "$LB"
cp -r "$SRC/distro/auto" "$SRC/distro/config" "$LB/"
find "$LB/auto" "$LB/config/hooks" -type f -exec sed -i 's/\r$//' {} + -exec chmod 755 {} +

install -Dm755 "$NAVAPKG"   "$INC/usr/bin/navapkg"
install -Dm755 "$SHELLBIN"  "$INC/usr/bin/nava-shell"
install -Dm644 "$ART/default.png" "$INC/usr/share/backgrounds/nava/default.png"
install -Dm644 "$ART/logo.svg"    "$INC/usr/share/nava/logo.svg"
install -Dm644 "$ART/logo-512.png" "$INC/usr/share/pixmaps/nava.png"
install -Dm644 "$ART/logo.svg"    "$INC/usr/share/icons/hicolor/scalable/apps/nava.svg"
install -Dm644 "$ART/lock.png"    "$INC/usr/share/nava/lock.png"
mkdir -p "$INC/usr/share/navapkg/repo"
cp "$REPO"/* "$INC/usr/share/navapkg/repo/"
install -Dm644 "$ART/background-1080.png" "$INC/usr/share/plymouth/themes/nava/background.png"
install -Dm644 "$ART/plymouth-mark.png" "$INC/usr/share/plymouth/themes/nava/mark.png"
install -Dm644 "$ART/track.png" "$INC/usr/share/plymouth/themes/nava/track.png"
install -Dm644 "$ART/fill.png"  "$INC/usr/share/plymouth/themes/nava/fill.png"
B=$INC/etc/calamares/branding/nava
install -Dm644 "$ART/logo-128.png" "$B/logo.png"
install -Dm644 "$ART/welcome.png"  "$B/welcome.png"
install -Dm644 "$ART/slide1.png"   "$B/slide1.png"
install -Dm644 "$ART/slide2.png"   "$B/slide2.png"
install -Dm644 "$ART/nava-splash.png" "$LB/config/includes.binary/nava-splash.png"
install -Dm644 "$ART/grub-splash.png" "$LB/config/includes.binary/nava-grub-splash.png"
install -Dm644 "$ART/nava-26.pf2"     "$LB/config/includes.binary/boot/grub/fonts/nava-26.pf2"
for s in "$ART"/sel_*.png; do install -Dm644 "$s" "$LB/config/includes.binary/$(basename "$s")"; done
# Normalise permissions: a Windows checkout marks everything executable.
find "$INC" "$LB/config/includes.binary" -type d -exec chmod 755 {} +
find "$INC" "$LB/config/includes.binary" -type f -exec chmod 644 {} +
chmod 755 "$INC/usr/bin/"* "$INC/usr/lib/nava/greetd-setup" "$INC/usr/lib/nava/hide-launchers"
find "$INC" -type f \( -name '*.desktop' -o -name '*.conf' -o -name '*.lua' -o -name '*.css' -o -name '*.ini' -o -name '*.toml' -o -name '*.override' -o -name '*.service' -o -name '*.script' -o -name '*.plymouth' -o -name '*.desc' -o -name '*.qml' -o -name 'config' -o -name 'nava-session' -o -name 'greetd-setup' \) -exec sed -i 's/\r$//' {} +
chmod 755 "$INC/usr/bin/nava-session" "$INC/usr/lib/nava/greetd-setup" "$INC/usr/lib/nava/hide-launchers"

if [ "$mode" = "stage" ]; then
    say "Staged in $LB (live-build not run)"
    exit 0
fi

fi  # end of sections 1-4

# ------------------------------------------------------------------ 5. ISO
cd "$LB"
rm -f "$LB"/*.iso
if [ "$mode" = "quick" ] || [ "$mode" = "quick-iso" ]; then
    [ -d "$LB/chroot/usr" ] || { echo "No existing chroot to reuse; run a full build first." >&2; exit 1; }
    say "Updating the existing system tree and rebuilding the ISO"
    C=$LB/chroot
    cp -a "$INC"/. "$C"/
    for m in proc sys dev dev/pts; do mount --bind "/$m" "$C/$m"; done
    trap 'for m in dev/pts dev sys proc; do umount "$C/$m" 2>/dev/null || true; done' EXIT
    # Install anything in the package lists that the existing tree is missing.
    cp /etc/resolv.conf "$C/etc/resolv.conf"
    pkgs=$(grep -hv '^\s*#' "$LB"/config/package-lists/*.list.chroot | tr -s ' \n' ' ')
    # Recover from an interrupted earlier run.
    DEBIAN_FRONTEND=noninteractive chroot "$C" dpkg --configure -a
    chroot "$C" apt-get update -qq
    DEBIAN_FRONTEND=noninteractive chroot "$C" apt-get install -y -qq --no-install-recommends $pkgs
    chroot "$C" apt-get clean
    sed -i 's/^# *en_US.UTF-8 UTF-8/en_US.UTF-8 UTF-8/' "$C/etc/locale.gen"
    chroot "$C" locale-gen
    chroot "$C" update-locale LANG=en_US.UTF-8
    chroot "$C" glib-compile-schemas /usr/share/glib-2.0/schemas
    chroot "$C" sh /usr/lib/nava/hide-launchers
    # Refresh the library cache now; otherwise systemd's ldconfig.service
    # rebuilds it on first boot (slow on a live system).
    chroot "$C" ldconfig
    touch "$C/etc/.updated" "$C/var/.updated"
    chroot "$C" update-initramfs -u -k all
    for m in dev/pts dev sys proc; do umount "$C/$m"; done
    trap - EXIT
    lb clean --binary >/dev/null 2>&1 || true
    # Regenerate live-build's config (ISO name, boot options) from auto/config.
    lb config >/dev/null
    lb binary 2>&1 | tee "$WORK/lb-build.log"
else
    say "Building the ISO with live-build (this takes a while)"
    lb config
    lb build 2>&1 | tee "$WORK/lb-build.log"
fi
if grep -q '^E: ' "$WORK/lb-build.log"; then
    echo "live-build reported errors:" >&2
    grep '^E: ' "$WORK/lb-build.log" >&2
    exit 1
fi
iso=$(ls -1 "$LB"/*.iso 2>/dev/null | head -n1 || true)
if [ -z "$iso" ]; then
    echo "live-build did not produce an ISO; see $WORK/lb-build.log" >&2
    exit 1
fi
mkdir -p "$SRC/out"
cp "$iso" "$SRC/out/"
(cd "$SRC/out" && sha256sum "$(basename "$iso")" > "$(basename "$iso").sha256")
say "Done: out/$(basename "$iso")"
