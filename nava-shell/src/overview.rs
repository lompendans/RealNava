//! Workspace overview (Super+Tab) — "As much space as you need."
//! One glass card per desk showing the apps on it; click to switch.

use gtk::{gio, prelude::*};
use std::rc::Rc;

use crate::hypr;
use crate::popup::Popup;

pub struct Overview {
    pub popup: Rc<Popup>,
    row: gtk::Box,
}

fn icon_for_class(class: &str) -> gtk::Image {
    let ids = [format!("{class}.desktop"), format!("{}.desktop", class.to_lowercase())];
    for id in &ids {
        if let Some(app) = gio::DesktopAppInfo::new(id) {
            if let Some(i) = app.icon() {
                return gtk::Image::from_gicon(&i);
            }
        }
    }
    match class {
        "foot" | "footclient" => crate::icons::app("terminal", 36),
        _ => gtk::Image::from_icon_name(&class.to_lowercase()),
    }
}

impl Overview {
    pub fn new(app: &gtk::Application) -> Rc<Self> {
        let popup = Popup::new(app, "nava-overview", gtk::Align::Center, gtk::Align::Center, 0, "overview-catcher");
        popup.panel.add_css_class("overview");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 28);
        popup.panel.append(&row);
        let ov = Rc::new(Overview { popup: popup.clone(), row });
        let w = Rc::downgrade(&ov);
        popup.set_on_open(move || {
            if let Some(o) = w.upgrade() {
                o.rebuild();
            }
        });
        ov
    }

    fn rebuild(&self) {
        while let Some(c) = self.row.first_child() {
            self.row.remove(&c);
        }
        let clients = hypr::clients();
        let active = hypr::active_workspace();
        let max = clients.iter().map(|c| c.workspace).chain([3, active]).max().unwrap_or(3);
        for id in 1..=max {
            let col = gtk::Box::new(gtk::Orientation::Vertical, 12);
            let card = gtk::Button::new();
            card.add_css_class("desk");
            card.add_css_class("glass");
            if id == active {
                card.add_css_class("active");
            }
            let flow = gtk::FlowBox::new();
            flow.set_selection_mode(gtk::SelectionMode::None);
            flow.set_max_children_per_line(4);
            flow.set_valign(gtk::Align::Center);
            flow.set_halign(gtk::Align::Center);
            flow.set_can_target(false);
            let here: Vec<_> = clients.iter().filter(|c| c.workspace == id).collect();
            if here.is_empty() {
                let l = gtk::Label::new(Some("Empty"));
                l.add_css_class("desk-empty");
                flow.insert(&l, -1);
            }
            for c in here {
                let img = icon_for_class(&c.class);
                img.set_pixel_size(36);
                img.set_tooltip_text(Some(&c.title));
                flow.insert(&img, -1);
            }
            card.set_child(Some(&flow));
            let p = self.popup.clone();
            card.connect_clicked(move |_| {
                hypr::focus_workspace(id);
                p.hide();
            });
            let label = gtk::Label::new(Some(&format!("DESK {id}")));
            label.add_css_class("desk-label");
            col.append(&card);
            col.append(&label);
            self.row.append(&col);
        }
    }
}
