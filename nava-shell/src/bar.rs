//! Top bar:  [wifi vol A]        • • •  Terminal        [14:32  Sat, April 10  78% ▮]

use gtk::{glib, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::rc::Rc;

use crate::{hypr, icons, sys};

pub struct Bar {
    pub win: gtk::ApplicationWindow,
    dots: gtk::Box,
    title: gtk::Label,
    time: gtk::Label,
    date: gtk::Label,
    batt_label: gtk::Label,
    batt_icon: gtk::Box,
    batt_fill: gtk::Box,
}

impl Bar {
    pub fn new(app: &gtk::Application, on_status: Rc<dyn Fn()>, on_pull: Rc<dyn Fn()>) -> Rc<Self> {
        let win = gtk::ApplicationWindow::new(app);
        win.init_layer_shell();
        win.set_layer(Layer::Top);
        win.set_namespace(Some("nava-bar"));
        win.set_anchor(Edge::Top, true);
        win.set_anchor(Edge::Left, true);
        win.set_anchor(Edge::Right, true);
        win.set_keyboard_mode(KeyboardMode::None);
        win.auto_exclusive_zone_enable();
        win.add_css_class("nava-surface");

        let center = gtk::CenterBox::new();
        center.add_css_class("bar");

        // Left: status pill
        let status = gtk::Button::new();
        status.add_css_class("pill");
        status.add_css_class("glass");
        let sb = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        sb.append(&icons::ui("wifi", 15, icons::INK));
        sb.append(&icons::ui("volume", 15, icons::INK));
        let a = gtk::Label::new(Some("A"));
        a.add_css_class("kbd-a");
        sb.append(&a);
        status.set_child(Some(&sb));
        status.set_tooltip_text(Some("Control Center"));
        status.connect_clicked(move |_| on_status());
        center.set_start_widget(Some(&status));

        // Center: workspace dots + active app
        let mid = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        mid.add_css_class("bar-center");
        let dots = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        dots.set_valign(gtk::Align::Center);
        let title = gtk::Label::new(Some("Nava OS"));
        title.add_css_class("bar-title");
        mid.append(&dots);
        mid.append(&title);
        center.set_center_widget(Some(&mid));

        // Right: clock pill
        let clock = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        clock.add_css_class("pill");
        clock.add_css_class("glass");
        let time = gtk::Label::new(None);
        time.add_css_class("tnum");
        let date = gtk::Label::new(None);
        let batt_label = gtk::Label::new(None);
        batt_label.add_css_class("tnum");
        let batt_icon = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        batt_icon.add_css_class("batt");
        batt_icon.set_valign(gtk::Align::Center);
        let batt_fill = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        batt_fill.add_css_class("batt-fill");
        batt_icon.append(&batt_fill);
        clock.append(&time);
        clock.append(&date);
        clock.append(&batt_label);
        clock.append(&batt_icon);
        center.set_end_widget(Some(&clock));

        // "Pull down. Everything's right there."
        let drag = gtk::GestureDrag::new();
        drag.connect_drag_update(move |g, _, dy| {
            if dy > 24.0 {
                g.set_state(gtk::EventSequenceState::Claimed);
                g.reset();
                on_pull();
            }
        });
        mid.add_controller(drag);

        win.set_child(Some(&center));
        let bar = Rc::new(Bar { win, dots, title, time, date, batt_label, batt_icon, batt_fill });
        bar.tick();
        bar.win.present();
        bar
    }

    pub fn tick(&self) {
        if let Ok(now) = glib::DateTime::now_local() {
            self.time.set_text(&now.format("%H:%M").unwrap_or_default());
            self.date.set_text(&now.format("%a, %B %-d").unwrap_or_default());
        }
        match sys::battery() {
            Some((pct, charging)) => {
                self.batt_label.set_visible(true);
                self.batt_icon.set_visible(true);
                self.batt_label.set_text(&format!("{pct}%"));
                self.batt_fill.set_size_request(((pct as i32) * 18 / 100).max(2), -1);
                if charging {
                    self.batt_icon.add_css_class("charging")
                } else {
                    self.batt_icon.remove_css_class("charging")
                }
            }
            None => {
                self.batt_label.set_visible(false);
                self.batt_icon.set_visible(false);
            }
        }
    }

    pub fn refresh(&self, active_ws: i64, occupied: &[i64], title: &str) {
        while let Some(c) = self.dots.first_child() {
            self.dots.remove(&c);
        }
        let max = occupied.iter().copied().chain([3, active_ws]).max().unwrap_or(3);
        for id in 1..=max {
            let b = gtk::Button::new();
            b.add_css_class("dot");
            if id == active_ws {
                b.add_css_class("active");
            } else if occupied.contains(&id) {
                b.add_css_class("occupied");
            }
            b.set_tooltip_text(Some(&format!("Desk {id}")));
            b.connect_clicked(move |_| hypr::focus_workspace(id));
            self.dots.append(&b);
        }
        self.title.set_text(if title.is_empty() { "Nava OS" } else { title });
    }
}

/// Friendly names for the bar title.
pub fn app_name(class: &str) -> String {
    let c = class.to_lowercase();
    let n = match c.as_str() {
        "foot" | "footclient" | "os.nava.terminal" => "Terminal",
        "org.gnome.nautilus" | "nautilus" => "Files",
        "org.gnome.texteditor" | "gnome-text-editor" | "os.nava.editor" => "Editor",
        "firefox-esr" | "firefox" => "Browser",
        "thunderbird" | "org.mozilla.thunderbird" => "Mail",
        "org.gnome.calendar" => "Calendar",
        "org.gnome.loupe" => "Photos",
        "os.nava.settings" => "Settings",
        "io.calamares.calamares" | "calamares" => "Installer",
        _ => "",
    };
    if !n.is_empty() {
        return n.to_string();
    }
    use gtk::gio::prelude::AppInfoExt;
    gtk::gio::DesktopAppInfo::new(&format!("{class}.desktop"))
        .map(|a| a.name().to_string())
        .unwrap_or_else(|| class.to_string())
}
