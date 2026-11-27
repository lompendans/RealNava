//! Control Center — "Pull down. Everything's right there."
//!
//!  ┌───────────────────────────┐ ┌──────────────────────┐
//!  │ (wifi) Wi-Fi  Home-5G      │ │ (moon) Focus  Off    │
//!  │ (bt)   Bluetooth  On       │ ├──────────────────────┤
//!  ├───────────────────────────┤ │ (☾) (☼) (▭) (⚙)      │
//!  │ 🔈 ━━━━━━━━━●──────        │ │ 78% ━━━━━━━━━━── ▮   │
//!  │ ☼  ━━━━━━━━━━━●────        │ └──────────────────────┘
//!  └───────────────────────────┘

use gtk::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

use crate::popup::Popup;
use crate::{icons, sys};

pub struct ControlCenter {
    pub popup: Rc<Popup>,
    wifi: (gtk::Button, gtk::Label),
    bt: (gtk::Button, gtk::Label),
    focus: (gtk::Button, gtk::Label),
    vol: gtk::Scale,
    bri: gtk::Scale,
    bri_row: gtk::Box,
    batt_label: gtk::Label,
    batt_bar: gtk::ProgressBar,
    batt_row: gtk::Box,
    syncing: Cell<bool>,
}

fn round_icon(name: &str) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    b.add_css_class("round");
    let img = icons::ui(name, 16, icons::INK);
    img.add_css_class("ink");
    let img_on = icons::ui(name, 16, icons::WHITE);
    img_on.add_css_class("white");
    b.append(&img);
    b.append(&img_on);
    b.set_valign(gtk::Align::Center);
    b
}

fn toggle_row(icon: &str, title: &str) -> (gtk::Button, gtk::Label) {
    let btn = gtk::Button::new();
    btn.add_css_class("cc-row");
    let h = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    h.append(&round_icon(icon));
    let v = gtk::Box::new(gtk::Orientation::Vertical, 0);
    v.set_valign(gtk::Align::Center);
    let t = gtk::Label::new(Some(title));
    t.add_css_class("cc-title");
    t.set_xalign(0.0);
    let sub = gtk::Label::new(None);
    sub.add_css_class("cc-sub");
    sub.set_xalign(0.0);
    v.append(&t);
    v.append(&sub);
    h.append(&v);
    btn.set_child(Some(&h));
    (btn, sub)
}

fn slider(icon: &str, min: f64) -> (gtk::Box, gtk::Scale) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.add_css_class("slider-row");
    row.append(&icons::ui(icon, 15, icons::INK));
    let s = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, 100.0, 1.0);
    s.set_hexpand(true);
    s.set_draw_value(false);
    row.append(&s);
    (row, s)
}

fn set_on(btn: &gtk::Button, on: bool) {
    if on {
        btn.add_css_class("on")
    } else {
        btn.remove_css_class("on")
    }
}

impl ControlCenter {
    pub fn new(app: &gtk::Application, open_settings: Rc<dyn Fn()>, cfg_toggle: Rc<dyn Fn(&str) -> bool>) -> Rc<Self> {
        // Drops down from the status pill: same left edge (the bar's 10px
        // padding), just below the pill.
        let popup = Popup::new(app, "nava-cc", gtk::Align::Start, gtk::Align::Start, 46, "cc-catcher");
        popup.panel.set_margin_start(10);
        popup.panel.add_css_class("glass");
        popup.panel.add_css_class("cc");

        let grid = gtk::Grid::new();
        grid.set_row_spacing(12);
        grid.set_column_spacing(12);

        // Network tile
        let net = gtk::Box::new(gtk::Orientation::Vertical, 4);
        net.add_css_class("tile");
        let wifi = toggle_row("wifi", "Wi-Fi");
        let bt = toggle_row("bluetooth", "Bluetooth");
        net.append(&wifi.0);
        net.append(&bt.0);
        grid.attach(&net, 0, 0, 1, 1);

        // Focus tile
        let focus = toggle_row("moon", "Focus");
        focus.0.add_css_class("tile");
        focus.0.set_valign(gtk::Align::Start);
        grid.attach(&focus.0, 1, 0, 1, 1);

        // Sliders tile
        let sliders = gtk::Box::new(gtk::Orientation::Vertical, 8);
        sliders.add_css_class("tile");
        let (vrow, vol) = slider("volume-low", 0.0);
        let (brow, bri) = slider("sun", 5.0);
        sliders.append(&vrow);
        sliders.append(&brow);
        grid.attach(&sliders, 0, 1, 1, 1);

        // Quick actions tile
        let quick = gtk::Box::new(gtk::Orientation::Vertical, 10);
        quick.add_css_class("tile");
        let qrow = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        qrow.set_halign(gtk::Align::Center);
        let mk = |icon: &str, tip: &str| {
            let b = gtk::Button::new();
            b.add_css_class("qbtn");
            b.set_child(Some(&round_icon(icon)));
            b.set_tooltip_text(Some(tip));
            qrow.append(&b);
            b
        };
        let dark_b = mk("moon", "Dark appearance");
        let night_b = mk("sun", "Night light");
        let disp_b = mk("display", "Displays");
        let set_b = mk("gear", "Settings");
        quick.append(&qrow);
        let batt_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        batt_row.add_css_class("batt-row");
        let batt_label = gtk::Label::new(Some("—"));
        batt_label.add_css_class("tnum");
        let batt_bar = gtk::ProgressBar::new();
        batt_bar.set_hexpand(true);
        batt_bar.set_valign(gtk::Align::Center);
        batt_bar.add_css_class("batt-bar");
        let batt_icon = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        batt_icon.add_css_class("batt");
        batt_icon.set_valign(gtk::Align::Center);
        let bf = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        bf.add_css_class("batt-fill");
        bf.set_size_request(14, -1);
        batt_icon.append(&bf);
        batt_row.append(&batt_label);
        batt_row.append(&batt_bar);
        batt_row.append(&batt_icon);
        quick.append(&batt_row);
        grid.attach(&quick, 1, 1, 1, 1);

        popup.panel.append(&grid);
        // Shown only once the background refresh confirms the hardware exists.
        brow.set_visible(false);
        batt_row.set_visible(false);

        let cc = Rc::new(ControlCenter {
            popup: popup.clone(),
            wifi,
            bt,
            focus,
            vol,
            bri,
            bri_row: brow,
            batt_label,
            batt_bar,
            batt_row,
            syncing: Cell::new(false),
        });

        // Wiring
        {
            let c = cc.clone();
            cc.wifi.0.connect_clicked(move |b| {
                let on = !b.has_css_class("on");
                sys::set_wifi(on);
                set_on(b, on);
                c.wifi.1.set_text(if on { "Connecting…" } else { "Off" });
            });
        }
        {
            let c = cc.clone();
            cc.bt.0.connect_clicked(move |b| {
                let on = !b.has_css_class("on");
                sys::set_bluetooth(on);
                set_on(b, on);
                c.bt.1.set_text(if on { "On" } else { "Off" });
            });
        }
        {
            let c = cc.clone();
            cc.focus.0.connect_clicked(move |b| {
                let on = !b.has_css_class("on");
                sys::set_focus_mode(on);
                set_on(b, on);
                c.focus.1.set_text(if on { "On" } else { "Off" });
            });
        }
        {
            let c = cc.clone();
            cc.vol.connect_value_changed(move |s| {
                if !c.syncing.get() {
                    sys::set_volume(s.value())
                }
            });
        }
        {
            let c = cc.clone();
            cc.bri.connect_value_changed(move |s| {
                if !c.syncing.get() {
                    sys::set_brightness(s.value())
                }
            });
        }
        {
            let t = cfg_toggle.clone();
            dark_b.connect_clicked(move |b| set_on(b, t("dark")));
        }
        {
            let t = cfg_toggle.clone();
            night_b.connect_clicked(move |b| set_on(b, t("night_light")));
        }
        {
            let p = popup.clone();
            disp_b.connect_clicked(move |_| {
                p.hide();
                sys::spawn("nwg-displays");
            });
        }
        {
            let p = popup.clone();
            set_b.connect_clicked(move |_| {
                p.hide();
                open_settings();
            });
        }
        {
            let weak = Rc::downgrade(&cc);
            let dark_b = dark_b.clone();
            let night_b = night_b.clone();
            popup.set_on_open(move || {
                if let Some(c) = weak.upgrade() {
                    let cfg = crate::config::load();
                    set_on(&dark_b, cfg.dark);
                    set_on(&night_b, cfg.night_light);
                    c.refresh();
                }
            });
        }
        cc
    }

    /// Gather status on a worker thread and apply it when ready, so a slow or
    /// missing system service can never freeze the shell.
    pub fn refresh(self: &Rc<Self>) {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(sys::status());
        });
        let weak = Rc::downgrade(self);
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(30), move || {
            match rx.try_recv() {
                Ok(st) => {
                    if let Some(c) = weak.upgrade() {
                        c.apply(&st);
                    }
                    gtk::glib::ControlFlow::Break
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                Err(_) => gtk::glib::ControlFlow::Break,
            }
        });
    }

    fn apply(&self, st: &sys::Status) {
        self.syncing.set(true);
        let (on, ssid) = st.wifi.clone();
        set_on(&self.wifi.0, on);
        self.wifi.1.set_text(&match (on, ssid) {
            (_, Some(s)) => s,
            (true, None) => "Not connected".into(),
            (false, None) => "Off".into(),
        });
        match st.bluetooth {
            Some(bt) => {
                self.bt.0.set_sensitive(true);
                set_on(&self.bt.0, bt);
                self.bt.1.set_text(if bt { "On" } else { "Off" });
            }
            None => {
                self.bt.0.set_sensitive(false);
                set_on(&self.bt.0, false);
                self.bt.1.set_text("No adapter");
            }
        }
        set_on(&self.focus.0, st.focus);
        self.focus.1.set_text(if st.focus { "On" } else { "Off" });
        self.vol.set_value(st.volume);
        match st.brightness {
            Some(b) => {
                self.bri_row.set_visible(true);
                self.bri.set_value(b);
            }
            None => self.bri_row.set_visible(false),
        }
        match st.battery {
            Some((pct, _)) => {
                self.batt_row.set_visible(true);
                self.batt_label.set_text(&format!("{pct}%"));
                self.batt_bar.set_fraction(pct as f64 / 100.0);
            }
            None => self.batt_row.set_visible(false),
        }
        self.syncing.set(false);
    }
}
