//! nava-shell — the Nava OS desktop.
//!
//!   nava-shell                 run the desktop (bar, dock, panels, wallpaper)
//!   nava-shell msg <command>   launcher | cc | overview | greeter | lock | reload | settings | quit
//!   nava-shell settings [page] open Settings

mod bar;
mod cc;
mod config;
mod dock;
mod greeter;
mod hypr;
mod icons;
mod launcher;
mod overview;
mod popup;
mod settings;
mod sys;

use gtk::{gdk, gio, glib, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

pub enum Msg {
    Cmd(String),
    Hypr,
}

const STYLE: &str = include_str!("style.css");

thread_local! {
    static CSS: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

pub fn load_css(cfg: &config::Config) {
    let Some(display) = gdk::Display::default() else { return };
    let css = format!(
        "@define-color accent {};\n{}",
        config::accent_color(&cfg.accent),
        STYLE
    );
    CSS.with(|c| {
        let mut c = c.borrow_mut();
        let provider = c.get_or_insert_with(|| {
            let p = gtk::CssProvider::new();
            gtk::style_context_add_provider_for_display(&display, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
            p
        });
        provider.load_from_string(&css);
    });
}

/// `NAVA_DEBUG=1 nava-shell` logs what the shell is doing to stderr.
pub fn debug(msg: &str) {
    if std::env::var_os("NAVA_DEBUG").is_some() {
        eprintln!("[nava-shell] {msg}");
    }
}

pub fn launch_desktop(id: &str) {
    match gio::DesktopAppInfo::new(id) {
        Some(app) => {
            let ctx = gdk::Display::default().map(|d| d.app_launch_context());
            let _ = app.launch(&[], ctx.as_ref());
        }
        None => sys::spawn(id.trim_end_matches(".desktop")),
    }
}

fn socket_path() -> PathBuf {
    let rt = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into());
    PathBuf::from(rt).join("nava-shell.sock")
}

fn send(cmd: &str) -> std::io::Result<()> {
    let mut s = UnixStream::connect(socket_path())?;
    writeln!(s, "{cmd}")
}

struct Shell {
    app: gtk::Application,
    bar: Rc<bar::Bar>,
    dock: Rc<dock::Dock>,
    cc: Rc<cc::ControlCenter>,
    launcher: Rc<launcher::Launcher>,
    overview: Rc<overview::Overview>,
    greeter: Rc<greeter::Greeter>,
    wallpaper: gtk::Picture,
}

impl Shell {
    fn handle(&self, m: Msg) {
        if let Msg::Cmd(c) = &m {
            debug(&format!("command {:?}", c.trim()));
        }
        match m {
            Msg::Hypr => self.refresh_hypr(),
            Msg::Cmd(c) => match c.trim() {
                "launcher" => {
                    self.cc.popup.hide();
                    self.overview.popup.hide();
                    self.launcher.popup.toggle()
                }
                "cc" => {
                    self.launcher.popup.hide();
                    self.cc.popup.toggle()
                }
                "overview" => {
                    self.launcher.popup.hide();
                    self.overview.popup.toggle()
                }
                "greeter" => self.greeter.show(),
                "lock" => launcher::run_action("lock"),
                "settings" => open_settings(),
                "reload" => self.reload(),
                "quit" => self.app.quit(),
                peek if peek.starts_with("cc-peek ") => {
                    // Test hook: hold the Control Center part-way pulled down.
                    let pct: f64 = peek[8..].trim().parse().unwrap_or(50.0);
                    self.cc.popup.peek(pct / 100.0);
                }
                other => eprintln!("nava-shell: unknown command {other:?}"),
            },
        }
    }

    fn reload(&self) {
        let cfg = config::load();
        load_css(&cfg);
        self.wallpaper.set_filename(Some(&cfg.wallpaper));
        self.greeter.set_wallpaper(&cfg.wallpaper);
        for w in self.app.windows() {
            if cfg.dark {
                w.add_css_class("dark")
            } else {
                w.remove_css_class("dark")
            }
        }
    }

    fn refresh_hypr(&self) {
        let clients = hypr::clients();
        let active = hypr::active_workspace();
        let mut occupied: Vec<i64> = clients.iter().map(|c| c.workspace).collect();
        occupied.sort();
        occupied.dedup();
        let title = hypr::active_window()
            .filter(|w| w.workspace == active)
            .map(|w| bar::app_name(&w.class))
            .unwrap_or_default();
        self.bar.refresh(active, &occupied, &title);
        self.dock.refresh(&clients);
    }
}

fn open_settings() {
    launch_desktop("os.nava.Settings.desktop");
}

fn wallpaper_surface(app: &gtk::Application, path: &str) -> gtk::Picture {
    let win = gtk::ApplicationWindow::new(app);
    win.init_layer_shell();
    win.set_layer(Layer::Background);
    win.set_namespace(Some("nava-wallpaper"));
    for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
        win.set_anchor(e, true);
    }
    win.set_exclusive_zone(-1);
    win.set_keyboard_mode(KeyboardMode::None);
    let pic = gtk::Picture::for_filename(path);
    pic.set_content_fit(gtk::ContentFit::Cover);
    pic.set_can_shrink(true);
    win.set_child(Some(&pic));
    win.present();
    pic
}

fn run_shell() -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id("os.nava.Shell")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(|app| {
        let cfg = config::load();
        load_css(&cfg);
        if cfg.night_light {
            sys::set_night_light(true);
        }

        let (tx, rx) = mpsc::channel::<Msg>();

        // Control socket for `nava-shell msg …` (bound from Hyprland keybinds).
        let path = socket_path();
        let _ = std::fs::remove_file(&path);
        match UnixListener::bind(&path) {
            Ok(listener) => {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    for s in listener.incoming().flatten() {
                        let mut line = String::new();
                        if BufReader::new(s).read_line(&mut line).is_ok()
                            && tx.send(Msg::Cmd(line)).is_err()
                        {
                            break;
                        }
                    }
                });
            }
            Err(e) => eprintln!("nava-shell: cannot bind {}: {e}", path.display()),
        }
        hypr::spawn_event_thread(tx.clone());

        let wallpaper = wallpaper_surface(app, &cfg.wallpaper);

        let toggle_cfg: Rc<dyn Fn(&str) -> bool> = {
            let tx = tx.clone();
            Rc::new(move |key: &str| {
                let mut c = config::load();
                let on = match key {
                    "dark" => {
                        c.dark = !c.dark;
                        sys::set_dark(c.dark);
                        c.dark
                    }
                    "night_light" => {
                        c.night_light = !c.night_light;
                        sys::set_night_light(c.night_light);
                        c.night_light
                    }
                    _ => false,
                };
                config::save(&c);
                let _ = tx.send(Msg::Cmd("reload".into()));
                on
            })
        };

        let cc = cc::ControlCenter::new(app, Rc::new(open_settings), toggle_cfg);
        let open_cc: Rc<dyn Fn()> = {
            let cc = cc.clone();
            Rc::new(move || cc.popup.toggle())
        };
        let bar = bar::Bar::new(app, open_cc, cc.popup.clone());
        let dock = dock::Dock::new(app, &cfg.dock);
        let launcher = launcher::Launcher::new(app);
        let overview = overview::Overview::new(app);
        let greeter = greeter::Greeter::new(app, &cfg.wallpaper);

        let shell = Rc::new(Shell {
            app: app.clone(),
            bar,
            dock,
            cc,
            launcher,
            overview,
            greeter,
            wallpaper,
        });
        shell.reload();
        shell.refresh_hypr();
        if cfg.greeter && std::env::var_os("NAVA_NO_GREETER").is_none() {
            shell.greeter.show();
        }

        {
            let shell = shell.clone();
            glib::timeout_add_local(Duration::from_millis(40), move || {
                while let Ok(m) = rx.try_recv() {
                    shell.handle(m);
                }
                glib::ControlFlow::Continue
            });
        }
        {
            let shell = shell.clone();
            glib::timeout_add_seconds_local(1, move || {
                shell.bar.tick();
                shell.greeter.tick();
                glib::ControlFlow::Continue
            });
        }
        // Keep the shell alive with no "normal" windows.
        std::mem::forget(app.hold());
    });
    app.run_with_args(&[] as &[&str])
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("msg") => {
            let cmd = args.get(2).map(String::as_str).unwrap_or("");
            if cmd == "settings" {
                open_settings();
                return glib::ExitCode::SUCCESS;
            }
            match send(cmd) {
                Ok(()) => glib::ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("nava-shell: is the shell running? ({e})");
                    glib::ExitCode::FAILURE
                }
            }
        }
        Some("settings") => settings::run(),
        Some("-h") | Some("--help") => {
            println!("usage: nava-shell [msg launcher|cc|overview|greeter|lock|reload|settings|quit] | settings [page]");
            glib::ExitCode::SUCCESS
        }
        _ => run_shell(),
    }
}
