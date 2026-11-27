//! Nava Settings (`nava-shell settings`, app id os.nava.Settings).

use gtk::{glib, prelude::*};
use std::process::Command;

use crate::config::{self, ACCENTS};
use crate::{icons, sys};

fn reload_shell() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).args(["msg", "reload"]).spawn();
    }
}

fn page(title: &str) -> (gtk::ScrolledWindow, gtk::Box) {
    let v = gtk::Box::new(gtk::Orientation::Vertical, 14);
    v.add_css_class("settings-page");
    let h = gtk::Label::new(Some(title));
    h.add_css_class("settings-h1");
    h.set_xalign(0.0);
    v.append(&h);
    let s = gtk::ScrolledWindow::new();
    s.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    s.set_child(Some(&v));
    (s, v)
}

fn card() -> gtk::Box {
    let c = gtk::Box::new(gtk::Orientation::Vertical, 10);
    c.add_css_class("settings-card");
    c
}

fn row(label: &str, w: &impl IsA<gtk::Widget>) -> gtk::Box {
    let r = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let l = gtk::Label::new(Some(label));
    l.set_xalign(0.0);
    l.set_hexpand(true);
    r.append(&l);
    r.append(w);
    r
}

fn caption(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class("caption");
    l.set_xalign(0.0);
    l.set_wrap(true);
    l
}

fn launch_button(label: &str, cmd: &'static str) -> gtk::Button {
    let b = gtk::Button::with_label(label);
    b.add_css_class("pill-button");
    b.set_halign(gtk::Align::Start);
    b.connect_clicked(move |_| sys::spawn(cmd));
    b
}

fn appearance() -> gtk::ScrolledWindow {
    let (s, v) = page("Appearance");
    let cfg = config::load();

    let c = card();
    c.append(&caption("COLOR · PASTEL · LIQUID GLASS"));
    let swatches = gtk::Box::new(gtk::Orientation::Horizontal, 18);
    let mut group: Option<gtk::ToggleButton> = None;
    for (name, swatch, _) in ACCENTS {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let b = gtk::ToggleButton::new();
        b.add_css_class("swatch");
        b.add_css_class(&format!("swatch-{name}"));
        b.set_tooltip_text(Some(name));
        let _ = swatch;
        if let Some(g) = &group {
            b.set_group(Some(g));
        } else {
            group = Some(b.clone());
        }
        b.set_active(cfg.accent == *name);
        let n = name.to_string();
        b.connect_toggled(move |b| {
            if b.is_active() {
                let mut c = config::load();
                c.accent = n.clone();
                config::save(&c);
                reload_shell();
            }
        });
        col.append(&b);
        let l = gtk::Label::new(Some(name));
        l.add_css_class("caption");
        col.append(&l);
        swatches.append(&col);
    }
    c.append(&swatches);
    v.append(&c);

    let c = card();
    let dark = gtk::Switch::new();
    dark.set_active(cfg.dark);
    dark.connect_state_set(|_, on| {
        let mut c = config::load();
        c.dark = on;
        config::save(&c);
        sys::set_dark(on);
        reload_shell();
        glib::Propagation::Proceed
    });
    c.append(&row("Dark appearance", &dark));
    let night = gtk::Switch::new();
    night.set_active(cfg.night_light);
    night.connect_state_set(|_, on| {
        let mut c = config::load();
        c.night_light = on;
        config::save(&c);
        sys::set_night_light(on);
        glib::Propagation::Proceed
    });
    c.append(&row("Night light", &night));
    let greet = gtk::Switch::new();
    greet.set_active(cfg.greeter);
    greet.connect_state_set(|_, on| {
        let mut c = config::load();
        c.greeter = on;
        config::save(&c);
        glib::Propagation::Proceed
    });
    c.append(&row("Show lock screen when signing in", &greet));
    v.append(&c);
    s
}

fn wallpaper_dirs() -> Vec<std::path::PathBuf> {
    let mut v = vec![std::path::PathBuf::from("/usr/share/backgrounds/nava")];
    if let Some(h) = std::env::var_os("HOME") {
        v.push(std::path::PathBuf::from(h).join(".local/share/backgrounds/nava"));
    }
    v
}

fn wallpapers() -> gtk::ScrolledWindow {
    let (s, v) = page("Wallpaper");
    let flow = gtk::FlowBox::new();
    flow.set_selection_mode(gtk::SelectionMode::None);
    flow.set_max_children_per_line(3);
    flow.set_column_spacing(14);
    flow.set_row_spacing(14);
    for dir in wallpaper_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        files.sort();
        for p in files {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
                continue;
            }
            let pic = gtk::Picture::for_filename(&p);
            pic.set_content_fit(gtk::ContentFit::Cover);
            pic.set_size_request(200, 120);
            let b = gtk::Button::new();
            b.add_css_class("wall-thumb");
            b.set_child(Some(&pic));
            let path = p.to_string_lossy().to_string();
            b.connect_clicked(move |_| {
                let mut c = config::load();
                c.wallpaper = path.clone();
                config::save(&c);
                reload_shell();
            });
            flow.insert(&b, -1);
        }
    }
    v.append(&flow);
    v.append(&caption("More wallpapers: navapkg install nava-wallpapers"));
    s
}

fn network() -> gtk::ScrolledWindow {
    let (s, v) = page("Network");
    let c = card();
    let (on, ssid) = sys::wifi();
    let sw = gtk::Switch::new();
    sw.set_active(on);
    sw.connect_state_set(|_, on| {
        sys::set_wifi(on);
        glib::Propagation::Proceed
    });
    c.append(&row("Wi-Fi", &sw));
    c.append(&caption(&format!("Connected to: {}", ssid.unwrap_or_else(|| "nothing".into()))));
    c.append(&launch_button("Choose a network…", "foot --app-id=os.nava.Terminal -e nmtui"));
    v.append(&c);
    s
}

fn bluetooth() -> gtk::ScrolledWindow {
    let (s, v) = page("Bluetooth");
    let c = card();
    let sw = gtk::Switch::new();
    sw.set_active(sys::bluetooth());
    sw.connect_state_set(|_, on| {
        sys::set_bluetooth(on);
        glib::Propagation::Proceed
    });
    c.append(&row("Bluetooth", &sw));
    c.append(&launch_button("Pair a device…", "blueman-manager"));
    v.append(&c);
    s
}

fn sound() -> gtk::ScrolledWindow {
    let (s, v) = page("Sound");
    let c = card();
    let sc = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    sc.set_value(sys::volume());
    sc.set_hexpand(true);
    sc.set_draw_value(false);
    sc.connect_value_changed(|s| sys::set_volume(s.value()));
    c.append(&row("Output volume", &sc));
    c.append(&launch_button("Open mixer…", "pavucontrol"));
    v.append(&c);
    s
}

fn displays() -> gtk::ScrolledWindow {
    let (s, v) = page("Displays");
    let c = card();
    c.append(&caption("Arrange monitors, set resolution and scale."));
    c.append(&launch_button("Arrange displays…", "nwg-displays"));
    v.append(&c);
    s
}

fn keyboard() -> gtk::ScrolledWindow {
    let (s, v) = page("Keyboard");
    let c = card();
    c.append(&caption("KEYBOARD FIRST"));
    for (k, what) in [
        ("Super + Space", "Command bar"),
        ("Super + Enter", "Terminal"),
        ("Super + A", "Control Center"),
        ("Super + Tab", "Workspace overview"),
        ("Super + 1 … 9", "Go to desk"),
        ("Super + Shift + 1 … 9", "Move window to desk"),
        ("Super + Arrows", "Move focus"),
        ("Super + F", "Fullscreen"),
        ("Super + V", "Float / tile window"),
        ("Super + Q", "Close window"),
        ("Super + L", "Lock"),
        ("Super + E", "Files"),
    ] {
        let l = gtk::Label::new(Some(k));
        l.add_css_class("kbd");
        c.append(&row(what, &l));
    }
    v.append(&c);
    s
}

fn software() -> gtk::ScrolledWindow {
    let (s, v) = page("Software");
    let c = card();
    c.append(&caption("NAVAPKG · OWN PACKAGES · ONE COMMAND"));
    let out = Command::new("navapkg")
        .args(["list", "--available"])
        .env("NO_COLOR", "1")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let installed = Command::new("navapkg")
        .args(["list"])
        .env("NO_COLOR", "1")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    for line in out.lines() {
        let mut it = line.split_whitespace();
        let (Some(name), Some(ver)) = (it.next(), it.next()) else { continue };
        let is_in = installed.lines().any(|l| l.split_whitespace().next() == Some(name));
        let b = gtk::Button::with_label(if is_in { "Installed" } else { "Install" });
        b.add_css_class("pill-button");
        b.set_sensitive(!is_in);
        let n = name.to_string();
        b.connect_clicked(move |b| {
            sys::spawn(&format!(
                "foot --app-id=os.nava.Terminal sh -c 'navapkg install {n}; echo; read -p \"Press Enter to close\" _'"
            ));
            b.set_label("Installing…");
            b.set_sensitive(false);
        });
        c.append(&row(&format!("{name}  {ver}"), &b));
    }
    if out.trim().is_empty() {
        c.append(&caption("No package lists yet. Run: navapkg update"));
    }
    v.append(&c);
    s
}

fn about() -> gtk::ScrolledWindow {
    let (s, v) = page("About");
    let c = card();
    c.set_halign(gtk::Align::Fill);
    if let Ok(svg) = std::fs::read_to_string("/usr/share/nava/logo.svg") {
        let img = icons::image_from_svg(&svg, 96);
        c.append(&img);
    }
    let w = gtk::Label::new(None);
    w.set_markup("<span weight='700'>Nava</span> <span weight='300' foreground='#6c7493'>OS</span>");
    w.add_css_class("wordmark");
    c.append(&w);
    let t = gtk::Label::new(None);
    t.set_markup("Simple. Fluid. <span foreground='#8a74e8'>Yours.</span>");
    t.add_css_class("tagline");
    c.append(&t);
    v.append(&c);

    let d = card();
    let os = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let get = |k: &str| {
        os.lines()
            .find_map(|l| l.strip_prefix(&format!("{k}=")))
            .map(|s| s.trim_matches('"').to_string())
            .unwrap_or_default()
    };
    for (k, val) in [
        ("Version", get("VERSION")),
        ("Based on", "Debian 14 \u{201c}forky\u{201d}".to_string()),
        ("Kernel", sys::kernel()),
        ("Processor", sys::cpu()),
        ("Memory", format!("{:.1} GB", sys::memory_gb())),
        ("Compositor", "Hyprland (Wayland)".to_string()),
    ] {
        let l = gtk::Label::new(Some(&val));
        l.add_css_class("dim");
        l.set_selectable(true);
        d.append(&row(k, &l));
    }
    v.append(&d);
    s
}

pub fn run() -> glib::ExitCode {
    let app = gtk::Application::builder().application_id("os.nava.Settings").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() {
            w.present();
            return;
        }
        crate::load_css(&config::load());
        let win = gtk::ApplicationWindow::new(app);
        win.set_title(Some("Settings"));
        win.set_default_size(900, 600);
        win.add_css_class("settings");

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_hexpand(true);
        let pages: Vec<(&str, &str, gtk::ScrolledWindow)> = vec![
            ("Appearance", "palette", appearance()),
            ("Wallpaper", "image", wallpapers()),
            ("Network", "wifi", network()),
            ("Bluetooth", "bluetooth", bluetooth()),
            ("Sound", "volume", sound()),
            ("Displays", "display", displays()),
            ("Keyboard", "keyboard", keyboard()),
            ("Software", "package", software()),
            ("About", "info", about()),
        ];
        let side = gtk::ListBox::new();
        side.add_css_class("sidebar");
        for (name, icon, w) in &pages {
            stack.add_named(w, Some(name));
            let r = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            r.append(&icons::ui(icon, 16, icons::INK));
            let l = gtk::Label::new(Some(name));
            l.set_xalign(0.0);
            r.append(&l);
            side.append(&r);
        }
        let names: Vec<String> = pages.iter().map(|p| p.0.to_string()).collect();
        let st = stack.clone();
        side.connect_row_selected(move |_, row| {
            if let Some(r) = row {
                st.set_visible_child_name(&names[r.index() as usize]);
            }
        });
        if let Some(r) = side.row_at_index(0) {
            side.select_row(Some(&r));
        }
        let start = std::env::args().nth(2);
        if let Some(name) = start {
            if let Some(i) = pages.iter().position(|p| p.0.eq_ignore_ascii_case(&name)) {
                side.select_row(side.row_at_index(i as i32).as_ref());
            }
        }

        let h = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let side_wrap = gtk::Box::new(gtk::Orientation::Vertical, 0);
        side_wrap.add_css_class("sidebar-wrap");
        side_wrap.append(&side);
        h.append(&side_wrap);
        h.append(&stack);
        win.set_child(Some(&h));
        win.present();
    });
    app.run_with_args(&[] as &[&str])
}
