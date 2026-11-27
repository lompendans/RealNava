//! Command bar (Super+Space) — "The interface appears when you call it."

use gtk::{gdk, gio, glib, prelude::*};
use std::cell::RefCell;
use std::rc::Rc;

use crate::popup::Popup;
use crate::{hypr, icons};

#[derive(Clone)]
enum Kind {
    App(gio::AppInfo),
    Action(&'static str, &'static str), // (id, icon)
}

#[derive(Clone)]
struct Entry {
    name: String,
    keywords: String,
    kind: Kind,
}

pub struct Launcher {
    pub popup: Rc<Popup>,
    entry: gtk::Entry,
    list: gtk::ListBox,
    all: RefCell<Vec<Entry>>,
    shown: RefCell<Vec<Entry>>,
}

/// Shown first when the query is empty, like the trailer.
const FEATURED: &[&str] = &["Terminal", "Files", "Editor", "Settings"];

fn actions() -> Vec<Entry> {
    [
        ("Lock Screen", "lock", "lock"),
        ("Log Out", "logout", "logout"),
        ("Restart", "restart", "restart"),
        ("Shut Down", "poweroff", "power"),
    ]
    .iter()
    .map(|(n, id, icon)| Entry {
        name: n.to_string(),
        keywords: format!("{n} {id} power session"),
        kind: Kind::Action(id, icon),
    })
    .collect()
}

impl Launcher {
    pub fn new(app: &gtk::Application) -> Rc<Self> {
        let popup = Popup::new(app, "nava-launcher", gtk::Align::Center, gtk::Align::Start, 110, "launcher-catcher");
        popup.panel.add_css_class("glass");
        popup.panel.add_css_class("launcher");

        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.add_css_class("search");
        row.append(&icons::ui("search", 16, "#7a8099"));
        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some("Type to search"));
        entry.set_hexpand(true);
        entry.add_css_class("search-entry");
        row.append(&entry);
        popup.panel.append(&row);

        let list = gtk::ListBox::new();
        list.add_css_class("results");
        list.set_selection_mode(gtk::SelectionMode::Browse);
        let scroll = gtk::ScrolledWindow::new();
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_max_content_height(340);
        scroll.set_propagate_natural_height(true);
        scroll.set_child(Some(&list));
        popup.panel.append(&scroll);

        let l = Rc::new(Launcher {
            popup: popup.clone(),
            entry,
            list,
            all: RefCell::new(Vec::new()),
            shown: RefCell::new(Vec::new()),
        });

        {
            let w = Rc::downgrade(&l);
            l.entry.connect_changed(move |_| {
                if let Some(l) = w.upgrade() {
                    l.filter();
                }
            });
        }
        {
            let w = Rc::downgrade(&l);
            l.entry.connect_activate(move |_| {
                if let Some(l) = w.upgrade() {
                    l.activate_selected();
                }
            });
        }
        {
            let w = Rc::downgrade(&l);
            l.list.connect_row_activated(move |_, row| {
                if let Some(l) = w.upgrade() {
                    l.list.select_row(Some(row));
                    l.activate_selected();
                }
            });
        }
        {
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            let w = Rc::downgrade(&l);
            keys.connect_key_pressed(move |_, key, _, _| {
                let Some(l) = w.upgrade() else { return glib::Propagation::Proceed };
                let delta = match key {
                    gdk::Key::Down | gdk::Key::Tab => 1,
                    gdk::Key::Up | gdk::Key::ISO_Left_Tab => -1,
                    _ => return glib::Propagation::Proceed,
                };
                l.move_selection(delta);
                glib::Propagation::Stop
            });
            l.entry.add_controller(keys);
        }
        {
            let w = Rc::downgrade(&l);
            popup.set_on_open(move || {
                if let Some(l) = w.upgrade() {
                    l.reload();
                    l.entry.set_text("");
                    l.filter();
                    l.entry.grab_focus();
                }
            });
        }
        l
    }

    fn reload(&self) {
        let mut v: Vec<Entry> = gio::AppInfo::all()
            .into_iter()
            .filter(|a| a.should_show())
            .map(|a| {
                let mut kw = a.name().to_string();
                if let Some(d) = a.description() {
                    kw.push(' ');
                    kw.push_str(&d);
                }
                kw.push(' ');
                kw.push_str(&a.executable().to_string_lossy());
                if let Some(da) = a.downcast_ref::<gio::DesktopAppInfo>() {
                    for k in da.keywords() {
                        kw.push(' ');
                        kw.push_str(&k);
                    }
                }
                Entry { name: a.name().to_string(), keywords: kw.to_lowercase(), kind: Kind::App(a) }
            })
            .collect();
        v.sort_by_key(|e| {
            let f = FEATURED.iter().position(|n| *n == e.name).unwrap_or(99);
            (f, e.name.to_lowercase())
        });
        v.extend(actions());
        *self.all.borrow_mut() = v;
    }

    fn filter(&self) {
        let q = self.entry.text().to_lowercase();
        let q = q.trim();
        let mut scored: Vec<(u8, Entry)> = self
            .all
            .borrow()
            .iter()
            .filter_map(|e| {
                let n = e.name.to_lowercase();
                let s = if q.is_empty() {
                    if matches!(e.kind, Kind::Action(..)) {
                        return None;
                    }
                    0
                } else if n.starts_with(q) {
                    0
                } else if n.split_whitespace().any(|w| w.starts_with(q)) {
                    1
                } else if n.contains(q) {
                    2
                } else if e.keywords.contains(q) {
                    3
                } else {
                    return None;
                };
                Some((s, e.clone()))
            })
            .collect();
        scored.sort_by_key(|(s, _)| *s);

        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let shown: Vec<Entry> = scored.into_iter().map(|(_, e)| e).take(40).collect();
        for e in &shown {
            let h = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            h.add_css_class("result");
            let icon_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            icon_box.add_css_class("result-icon");
            let img = match &e.kind {
                Kind::App(a) => a
                    .icon()
                    .map(|i| gtk::Image::from_gicon(&i))
                    .unwrap_or_else(|| gtk::Image::from_icon_name("application-x-executable")),
                Kind::Action(_, icon) => icons::ui(icon, 14, icons::INK),
            };
            img.set_pixel_size(18);
            icon_box.append(&img);
            h.append(&icon_box);
            let name = gtk::Label::new(Some(&e.name));
            name.set_xalign(0.0);
            name.set_hexpand(true);
            name.add_css_class("result-name");
            h.append(&name);
            let tag = gtk::Label::new(Some(match e.kind {
                Kind::App(_) => "App",
                Kind::Action(..) => "Action",
            }));
            tag.add_css_class("result-tag");
            h.append(&tag);
            self.list.append(&h);
        }
        *self.shown.borrow_mut() = shown;
        if let Some(r) = self.list.row_at_index(0) {
            self.list.select_row(Some(&r));
        }
    }

    fn move_selection(&self, delta: i32) {
        let n = self.shown.borrow().len() as i32;
        if n == 0 {
            return;
        }
        let cur = self.list.selected_row().map(|r| r.index()).unwrap_or(0);
        let next = (cur + delta).rem_euclid(n);
        if let Some(r) = self.list.row_at_index(next) {
            self.list.select_row(Some(&r));
            r.grab_focus();
            self.entry.grab_focus_without_selecting();
        }
    }

    fn activate_selected(&self) {
        let idx = self.list.selected_row().map(|r| r.index()).unwrap_or(0) as usize;
        let Some(e) = self.shown.borrow().get(idx).cloned() else { return };
        self.popup.hide();
        match e.kind {
            Kind::App(a) => {
                let ctx = gdk::Display::default().map(|d| d.app_launch_context());
                let _ = a.launch(&[], ctx.as_ref());
            }
            Kind::Action(id, _) => run_action(id),
        }
    }
}

pub fn run_action(id: &str) {
    match id {
        "lock" => crate::sys::spawn("hyprlock"),
        "logout" => hypr::exit_session(),
        "restart" => crate::sys::spawn("systemctl reboot"),
        "poweroff" => crate::sys::spawn("systemctl poweroff"),
        _ => {}
    }
}
