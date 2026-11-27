//! Lock-screen greeting shown when the session starts: big thin clock, date,
//! "Swipe up to unlock" and a home bar. Swipe up, click or press a key to enter.
//!
//! This is a presentation layer, like a phone's lock screen after boot. The
//! *secure* lock (Super+L, idle, lid close) is hyprlock, styled to match.

use gtk::{gdk, glib, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::rc::Rc;
use std::time::Duration;

use crate::icons;

pub struct Greeter {
    pub win: gtk::ApplicationWindow,
    stage: gtk::Overlay,
    picture: gtk::Picture,
    time: gtk::Label,
    date: gtk::Label,
}

impl Greeter {
    pub fn new(app: &gtk::Application, wallpaper: &str) -> Rc<Self> {
        let win = gtk::ApplicationWindow::new(app);
        win.init_layer_shell();
        win.set_layer(Layer::Overlay);
        win.set_namespace(Some("nava-greeter"));
        for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            win.set_anchor(e, true);
        }
        win.set_exclusive_zone(-1);
        win.add_css_class("nava-surface");

        let stage = gtk::Overlay::new();
        stage.add_css_class("greeter");
        let picture = gtk::Picture::for_filename(wallpaper);
        picture.set_content_fit(gtk::ContentFit::Cover);
        picture.set_can_shrink(true);
        stage.set_child(Some(&picture));

        let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
        col.set_halign(gtk::Align::Center);
        let lock = icons::ui("lock", 18, "rgba(255,255,255,0.9)");
        lock.add_css_class("greeter-lock");
        col.append(&lock);
        let time = gtk::Label::new(None);
        time.add_css_class("greeter-time");
        col.append(&time);
        let date = gtk::Label::new(None);
        date.add_css_class("greeter-date");
        col.append(&date);
        stage.add_overlay(&col);

        let foot = gtk::Box::new(gtk::Orientation::Vertical, 14);
        foot.set_valign(gtk::Align::End);
        foot.set_halign(gtk::Align::Center);
        foot.set_margin_bottom(28);
        let hint = gtk::Label::new(Some("Swipe up to unlock"));
        hint.add_css_class("greeter-hint");
        foot.append(&hint);
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        bar.add_css_class("home-bar");
        bar.set_halign(gtk::Align::Center);
        foot.append(&bar);
        stage.add_overlay(&foot);

        win.set_child(Some(&stage));
        let g = Rc::new(Greeter { win, stage, picture, time, date });
        g.tick();

        let drag = gtk::GestureDrag::new();
        {
            let w = Rc::downgrade(&g);
            drag.connect_drag_end(move |_, _, dy| {
                if let Some(g) = w.upgrade() {
                    if dy < -40.0 {
                        g.dismiss();
                    }
                }
            });
        }
        g.stage.add_controller(drag);
        let click = gtk::GestureClick::new();
        {
            let w = Rc::downgrade(&g);
            click.connect_released(move |_, _, _, _| {
                if let Some(g) = w.upgrade() {
                    g.dismiss();
                }
            });
        }
        g.stage.add_controller(click);
        let keys = gtk::EventControllerKey::new();
        {
            let w = Rc::downgrade(&g);
            keys.connect_key_pressed(move |_, k, _, _| {
                if let Some(g) = w.upgrade() {
                    if matches!(k, gdk::Key::Return | gdk::Key::space | gdk::Key::Up | gdk::Key::Escape | gdk::Key::KP_Enter) {
                        g.dismiss();
                        return glib::Propagation::Stop;
                    }
                }
                glib::Propagation::Proceed
            });
        }
        g.win.add_controller(keys);
        g
    }

    pub fn set_wallpaper(&self, path: &str) {
        self.picture.set_filename(Some(path));
    }

    pub fn tick(&self) {
        if let Ok(now) = glib::DateTime::now_local() {
            self.time.set_text(&now.format("%H:%M").unwrap_or_default());
            self.date.set_text(&now.format("%A, %B %-d").unwrap_or_default());
        }
    }

    pub fn show(&self) {
        self.tick();
        self.stage.remove_css_class("leaving");
        self.win.set_keyboard_mode(KeyboardMode::Exclusive);
        self.win.present();
    }

    pub fn dismiss(&self) {
        if self.stage.has_css_class("leaving") {
            return;
        }
        self.stage.add_css_class("leaving");
        self.win.set_keyboard_mode(KeyboardMode::None);
        let win = self.win.clone();
        glib::timeout_add_local_once(Duration::from_millis(420), move || win.set_visible(false));
    }
}
