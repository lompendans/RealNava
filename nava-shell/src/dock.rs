//! Dock: glass shelf of app tiles, a divider and the trash.

use gtk::{gio, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::rc::Rc;

use crate::hypr::{self, Client};
use crate::{icons, launch_desktop, sys};

struct Item {
    classes: Vec<String>,
    dot: gtk::Box,
    button: gtk::Button,
}

pub struct Dock {
    pub win: gtk::ApplicationWindow,
    items: Vec<Item>,
}

fn classes_for(key: &str, desktop_id: &str) -> Vec<String> {
    let mut v = vec![desktop_id.trim_end_matches(".desktop").to_lowercase()];
    if let Some(app) = gio::DesktopAppInfo::new(desktop_id) {
        if let Some(wm) = app.startup_wm_class() {
            v.push(wm.to_lowercase());
        }
    }
    let extra: &[&str] = match key {
        "terminal" => &["foot", "footclient"],
        "browser" => &["firefox-esr", "firefox"],
        "mail" => &["thunderbird", "org.mozilla.thunderbird"],
        "files" => &["org.gnome.nautilus", "nautilus"],
        _ => &[],
    };
    v.extend(extra.iter().map(|s| s.to_string()));
    v
}

impl Dock {
    pub fn new(app: &gtk::Application, pinned: &[(String, String)]) -> Rc<Self> {
        let win = gtk::ApplicationWindow::new(app);
        win.init_layer_shell();
        win.set_layer(Layer::Top);
        win.set_namespace(Some("nava-dock"));
        win.set_anchor(Edge::Bottom, true);
        win.set_margin(Edge::Bottom, 10);
        win.set_keyboard_mode(KeyboardMode::None);
        win.auto_exclusive_zone_enable();
        win.add_css_class("nava-surface");

        let shelf = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        shelf.add_css_class("dock");
        shelf.add_css_class("glass");

        let mut items = Vec::new();
        for (key, desktop_id) in pinned {
            let b = gtk::Button::new();
            b.add_css_class("dock-item");
            let col = gtk::Box::new(gtk::Orientation::Vertical, 3);
            col.append(&icons::app(key, 40));
            let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            dot.add_css_class("run-dot");
            dot.set_halign(gtk::Align::Center);
            col.append(&dot);
            b.set_child(Some(&col));
            b.set_tooltip_text(Some(&crate::bar::app_name(desktop_id.trim_end_matches(".desktop"))));
            shelf.append(&b);
            items.push(Item { classes: classes_for(key, desktop_id), dot, button: b });
        }

        let sep = gtk::Separator::new(gtk::Orientation::Vertical);
        sep.add_css_class("dock-sep");
        shelf.append(&sep);

        let trash = gtk::Button::new();
        trash.add_css_class("dock-item");
        let col = gtk::Box::new(gtk::Orientation::Vertical, 3);
        col.append(&icons::app("trash", 40));
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.add_css_class("run-dot");
        spacer.set_opacity(0.0);
        col.append(&spacer);
        trash.set_child(Some(&col));
        trash.set_tooltip_text(Some("Trash"));
        trash.connect_clicked(|_| sys::spawn("nautilus trash:///"));
        shelf.append(&trash);

        win.set_child(Some(&shelf));
        let dock = Rc::new(Dock { win, items });

        for (i, (_, desktop_id)) in pinned.iter().enumerate() {
            let id = desktop_id.clone();
            let classes = dock.items[i].classes.clone();
            dock.items[i].button.connect_clicked(move |_| {
                let clients = hypr::clients();
                if let Some(c) = clients.iter().find(|c| classes.contains(&c.class.to_lowercase())) {
                    hypr::focus_workspace(c.workspace);
                    hypr::focus_window(&c.address);
                } else {
                    launch_desktop(&id);
                }
            });
        }
        dock.win.present();
        dock
    }

    pub fn refresh(&self, clients: &[Client]) {
        for it in &self.items {
            let running = clients.iter().any(|c| it.classes.contains(&c.class.to_lowercase()));
            if running {
                it.dot.add_css_class("on")
            } else {
                it.dot.remove_css_class("on")
            }
        }
    }
}
