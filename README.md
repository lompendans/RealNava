<p align="center">
  <img src="docs/realnava-banner.png" alt="RealNava — NavaOS, except it's real." width="100%">
</p>

<p align="center">
  <a href="../../releases/latest"><b>⬇ Download the ISO</b></a> ·
  <a href="#build-it-yourself">Build it yourself</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#navapkg">navapkg</a>
</p>

---

**RealNava** is the source for **Nava OS 1.0**, a Linux distribution that boots on real hardware and in VMs. It has a liquid-glass desktop written in Rust and its own package manager, `navapkg`. Everything you see in the Nava OS trailer runs in this ISO: the lock screen, the glass top bar and dock, the pull-down Control Center, the command bar, tiling, workspaces and `navapkg install editor`.

<p align="center">
  <img src="docs/screenshots/desktop.jpg" alt="The Nava OS desktop" width="90%">
</p>

## Highlights

- **Liquid glass, for real.** Hyprland blurs and brightens everything behind every panel and translucent window. You get squircle corners, spring animations and one motion curve, `cubic-bezier(.2,.8,.2,1)`, everywhere.
- **nava-shell (Rust + GTK4).** The whole desktop is one native program: wallpaper, top bar, dock, Control Center, command bar, lock screen, workspace overview and Settings.
- **navapkg (Rust).** Nava's own package manager. It uses the `.nava` format and a sha256-checksummed repo index. Normal users install without sudo, and Debian dependencies come through apt.
- **A real distro.** It's built on Debian 14 "forky", Debian's next stable release, due in 2027. You get its kernel, drivers, firmware and thousands of packages underneath.
- **Installable.** It's a live ISO with a Nava-branded installer (Calamares), and it boots with UEFI (including Secure Boot) or BIOS.

## Screenshots

All screenshots are of the real ISO running in QEMU and VirtualBox, apart from the workspace overview, which comes from the project's headless UI test.

| | |
|---|---|
| ![Boot menu](docs/screenshots/boot-menu.jpg) **Boot menu:** full-HD GRUB theme in Inter | ![Lock screen](docs/screenshots/lock-screen.jpg) **Lock screen:** "Swipe up to unlock" |
| ![Desktop](docs/screenshots/desktop.jpg) **01 Desktop:** "Calm by default. Glass by design." | ![Control Center](docs/screenshots/control-center.jpg) **02 Control Center:** "Pull down. Everything's right there." |
| ![Command bar](docs/screenshots/command-bar.jpg) **03 Command bar:** "The interface appears when you call it." | ![Terminal](docs/screenshots/terminal-navapkg.jpg) **04 Terminal:** "Own packages. One command." |
| ![Tiling](docs/screenshots/tiling.jpg) **05 Tiling:** "Windows find their own place." | ![Workspaces](docs/screenshots/workspaces.jpg) **06 Workspaces:** "As much space as you need." |
| ![Settings](docs/screenshots/settings.jpg) **07 Design:** pastel accents (ice, rose, peach, lilac, sage) | ![Installer](docs/screenshots/installer.jpg) **Installer:** Calamares, Nava-branded |

## Try it

1. Download `nava-os-1.0-amd64.hybrid.iso` from [Releases](../../releases/latest). Check it against the `.sha256` file next to it.
2. Write it to a USB stick (Rufus, balenaEtcher or `dd`), or boot it in a VM.
3. It signs you in automatically as `nava` (password `live`) and shows the lock screen. Swipe up, click or press Enter.
4. To install, open the command bar with **Super + Space**, type `install` and press Enter.

**In a VM:**
- **VirtualBox:** use EFI, the VMSVGA display and 3D acceleration on; `run-vbox.ps1` sets this up.
- **QEMU:** use `run-vm.ps1`; it uses WHPX acceleration on Windows when available.
- **Blur:** if the VM has no 3D acceleration, Nava turns blur off automatically, so the glass looks flat. Real hardware shows the full effect.

### Keys

| Keys | Action |
|---|---|
| **Super + Space** | Command bar |
| **Super + A** (or drag down from the top bar) | Control Center |
| **Super + Tab** | Workspace overview |
| **Super + 1…9** / **Shift** | Go to desk / move window there |
| **Super + Enter** | Terminal |
| **Super + E** | Files |
| **Super + ,** | Settings |
| **Super + Q · F · V** | Close · fullscreen · float |
| **Super + L** | Lock |
| **Print** / **Shift + Print** | Screenshot / area screenshot |

## navapkg

```text
nava ~ navapkg install editor
syncing   nava-core  3 packages
✓ repositories up to date
fetching  editor 2.4.1  ██████████████████████ 100%
✓ installed in 0.0 s
```

| Command | What it does |
|---|---|
| `navapkg update` | Sync repository indexes |
| `navapkg search [query]` | Find packages |
| `navapkg install <pkg>…` | Install with dependencies |
| `navapkg remove <pkg>…` | Remove (refuses while another package needs it) |
| `navapkg upgrade` | Update everything |
| `navapkg info <pkg>` / `files <pkg>` | Details / files a package owns |
| `navapkg list [--available]` | Installed (or available) packages |
| `navapkg build <dir> -o <out>` | Make a `.nava` from `manifest.toml` + `root/` |
| `navapkg index <dir>` | Write `index.toml` for a folder of `.nava` files |

**How it works**

- **Format:** a `.nava` file is a gzipped tar holding `.NAVA/manifest.toml` and a `root/` tree laid out from `/`.
- **Repos:** `/etc/navapkg/repos.toml` lists `file://` or `https://` repos. Each repo serves an `index.toml` with the sha256 and size of every package, and a package that doesn't match is refused.
- **No sudo needed:** as a normal user, packages that only ship files under `usr/` install into `~/.local`. As root, they install system-wide. `--root DIR` targets another filesystem, which is how the ISO build uses it.
- **Debian underneath:** a manifest's `deb_depends` are installed through apt when you run as root.
- **Safety:** navapkg rejects `..` and absolute paths, refuses to write through symlinks that leave the prefix, catches files owned by another package, and rolls back a failed install.

The ISO ships the `nava-core` repo with `editor` 2.4.1, `nava-fetch` and `nava-wallpapers`. Their sources are in [`packages/`](packages/).

## How it's built

```text
┌──────────────────────────────────────────────────────────────┐
│ nava-shell (Rust, GTK4, layer-shell)                         │
│   wallpaper · bar · dock · Control Center · command bar      │
│   lock screen · overview · Settings                          │
├──────────────────────────────────────────────────────────────┤
│ Hyprland 0.57 (Wayland), Lua config                          │
│   glass blur · rounded corners · spring motion · tiling      │
├──────────────────────────────────────────────────────────────┤
│ Apps: foot · Nautilus · Text Editor · Firefox · Thunderbird  │
│       Calendar · Image Viewer        navapkg (Rust)          │
├──────────────────────────────────────────────────────────────┤
│ Debian 14 "forky": Linux kernel · systemd · greetd ·         │
│ PipeWire · NetworkManager · Plymouth · Calamares             │
└──────────────────────────────────────────────────────────────┘
```

| Path | What's in it |
|---|---|
| [`nava-shell/`](nava-shell/) | The desktop shell and Settings app (Rust, GTK4, gtk4-layer-shell) |
| [`navapkg/`](navapkg/) | The package manager (Rust) |
| [`packages/`](packages/) | Sources for the `nava-core` packages |
| [`distro/`](distro/) | live-build config: package lists, hooks, and the Hyprland, hyprlock, foot, mako, greetd, Plymouth and Calamares configuration |
| [`assets/`](assets/) | Wallpaper, Nava OS logo, wordmark |
| [`scripts/build.sh`](scripts/build.sh) | Compile, then render art, then build the repo, stage files and run live-build |
| [`scripts/ui-test.sh`](scripts/ui-test.sh) | Headless UI test: runs nava-shell in a virtual Wayland session and screenshots every panel |
| `run-vm.ps1` / `run-vbox.ps1` | Boot the ISO in QEMU or VirtualBox |

## Build it yourself

You need Docker. On Windows, use Docker Desktop.

```powershell
.\build.ps1          # full build, ~25 min the first time
.\build.ps1 quick    # reuse the built system, rebuild the ISO only (~8 min)
```

On Linux:

```sh
docker build -t nava-build -f Dockerfile.build .
docker run --rm -v "$PWD:/src" -v nava-work:/work nava-build bash /src/scripts/build.sh stage
docker run --rm --privileged -v "$PWD:/src" -v nava-work:/work nava-build bash /src/scripts/build.sh iso
```

The result is `out/nava-os-1.0-amd64.hybrid.iso` plus its `.sha256`.

**Notes from building on Windows:**
- **Source copying:** the source is copied into a Docker volume instead of being bind-mounted, because Docker Desktop's file sharing can freeze during long builds.
- **Privileges:** only live-build runs privileged. Compiling and art rendering run unprivileged, because ImageMagick inside a privileged container has deadlocked the Docker VM.

**Tests:**
- `cargo test -p navapkg` runs the package manager's tests.
- `scripts/ui-test.sh` screenshots the shell's panels headlessly, including with a deliberately hanging system tool, to prove the shell never freezes.

## Under the hood

| Layer | What it is |
|---|---|
| Base | Debian 14 "forky", Linux kernel, systemd |
| Compositor | Hyprland 0.57, configured in Lua |
| Desktop | `nava-shell`, in Rust with GTK4 and gtk4-layer-shell |
| Packages | `navapkg` (Rust) on top of dpkg/apt |
| Sign-in and lock | greetd (live auto sign-in; tuigreet when installed), hyprlock, hypridle |
| Boot | Plymouth "nava" splash and a full-HD GRUB theme |
| Installer | Calamares with Nava branding |
| Type and icons | Inter, JetBrains Mono, and a 1.5 pt-stroke icon set on a 24 grid |

## Known limits

- **`uname` and the compositor:** `uname` reports the Linux kernel, and the compositor is Hyprland. The Nava-specific layer is the shell, Settings, navapkg, the packages, the configuration and the artwork.
- **Debian forky** is Debian's testing branch until its 2027 release, so packages move. Rebuild to pick up fixes.
- **navapkg indexes aren't signed yet.** Integrity comes from sha256 plus the transport. Add index signing before hosting a public repo.
- **VMs without 3D acceleration** render in software, so blur is off there.

## License

The code is MIT; see [LICENSE](LICENSE). Nava OS name, logo, wallpaper and artwork © Nava OS.
