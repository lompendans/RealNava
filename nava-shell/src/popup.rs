//! Full-screen transparent overlay surface that hosts a glass panel.
//! Clicking outside the panel or pressing Escape closes it; open/close
//! animate with the Nava "standard" curve (see style.css).

use gtk::{gdk, glib, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Popup {
    pub win: gtk::ApplicationWindow,
    pub panel: gtk::Box,
    open: Cell<bool>,
    on_open: RefCell<Option<Box<dyn Fn()>>>,
}

impl Popup {
    pub fn new(
        app: &gtk::Application,
        namespace: &str,
        halign: gtk::Align,
        valign: gtk::Align,
        margin_top: i32,
        extra_class: &str,
    ) -> Rc<Self> {
        let win = gtk::ApplicationWindow::new(app);
        win.init_layer_shell();
        win.set_layer(Layer::Overlay);
        win.set_namespace(Some(namespace));
        for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            win.set_anchor(e, true);
        }
        win.set_exclusive_zone(-1);
        win.set_keyboard_mode(KeyboardMode::None);
        win.add_css_class("nava-surface");

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("catcher");
        root.add_css_class(extra_class);
        let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
        panel.add_css_class("popup");
        panel.set_halign(halign);
        panel.set_valign(valign);
        panel.set_margin_top(margin_top);
        // Centered panels need the full height to center within.
        panel.set_vexpand(valign != gtk::Align::Start);
        root.append(&panel);
        win.set_child(Some(&root));

        let p = Rc::new(Popup { win, panel, open: Cell::new(false), on_open: RefCell::new(None) });

        let click = gtk::GestureClick::new();
        {
            let weak = Rc::downgrade(&p);
            let root2 = root.clone();
            click.connect_pressed(move |_, _, x, y| {
                let Some(p) = weak.upgrade() else { return };
                let picked = root2.pick(x, y, gtk::PickFlags::DEFAULT);
                let inside = picked
                    .map(|w| w == p.panel.clone().upcast::<gtk::Widget>() || w.is_ancestor(&p.panel))
                    .unwrap_or(false);
                if !inside {
                    p.hide();
                }
            });
        }
        root.add_controller(click);

        let keys = gtk::EventControllerKey::new();
        {
            let weak = Rc::downgrade(&p);
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    if let Some(p) = weak.upgrade() {
                        p.hide();
                    }
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
        }
        p.win.add_controller(keys);
        p
    }

    pub fn set_on_open(&self, f: impl Fn() + 'static) {
        *self.on_open.borrow_mut() = Some(Box::new(f));
    }

    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    pub fn show(&self) {
        if self.open.replace(true) {
            crate::debug("popup already open");
            return;
        }
        crate::debug("popup: refreshing contents");
        if let Some(f) = self.on_open.borrow().as_ref() {
            f();
        }
        crate::debug("popup: presenting");
        self.win.set_keyboard_mode(KeyboardMode::Exclusive);
        self.panel.add_css_class("open");
        self.win.present();
        crate::debug(&format!("popup: presented, mapped={}", self.win.is_mapped()));
    }

    pub fn hide(&self) {
        if !self.open.replace(false) {
            return;
        }
        self.panel.remove_css_class("open");
        self.win.set_keyboard_mode(KeyboardMode::None);
        // Unmap now; Hyprland plays the layersOut animation.
        self.win.set_visible(false);
    }

    pub fn toggle(&self) {
        if self.is_open() {
            self.hide()
        } else {
            self.show()
        }
    }
}
