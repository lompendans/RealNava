//! Full-screen transparent overlay surface that hosts a glass panel.
//! Clicking outside the panel or pressing Escape closes it.
//!
//! Two kinds:
//! * plain (`new`): the panel appears in place and Hyprland animates the layer;
//! * pull-down (`new_pull_down`): the panel hangs from the top edge, centered,
//!   and slides down. A drag from the top bar moves it with the pointer
//!   (`drag_begin` / `drag_update` / `drag_end`); letting go snaps it open or
//!   shut. Animation is timer-driven so it never depends on frame callbacks.

use gtk::{gdk, glib, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Fraction of the panel that must be pulled down for a release to open it.
const SNAP_OPEN: f64 = 0.35;
/// Full open/close slide duration.
const SLIDE_MS: f64 = 300.0;

pub struct Popup {
    pub win: gtk::ApplicationWindow,
    pub panel: gtk::Box,
    open: Cell<bool>,
    on_open: RefCell<Option<Box<dyn Fn()>>>,
    /// Pull-down mode: the clipping container the panel slides inside.
    reveal: Option<gtk::Fixed>,
    progress: Cell<f64>,
    drag_from: Cell<f64>,
    anim: RefCell<Option<glib::SourceId>>,
    /// Pull-down: currently ignoring pointer input.
    through: Cell<bool>,
    /// Pull-down: a drag from the top bar is in progress.
    pulling: Cell<bool>,
    /// Called whenever a pull ends, however it ended.
    on_pull_end: RefCell<Option<Box<dyn Fn()>>>,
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
        Self::build(app, namespace, halign, valign, margin_top, extra_class, false)
    }

    /// A centered sheet that slides down from just under the top bar.
    pub fn new_pull_down(app: &gtk::Application, namespace: &str, margin_top: i32, extra_class: &str) -> Rc<Self> {
        Self::build(app, namespace, gtk::Align::Center, gtk::Align::Start, margin_top, extra_class, true)
    }

    fn build(
        app: &gtk::Application,
        namespace: &str,
        halign: gtk::Align,
        valign: gtk::Align,
        margin_top: i32,
        extra_class: &str,
        pull_down: bool,
    ) -> Rc<Self> {
        let win = gtk::ApplicationWindow::new(app);
        // No client-side decorations: otherwise GTK rewrites the input region
        // on every resize, undoing click-through.
        win.set_decorated(false);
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

        let reveal = if pull_down {
            // The panel is placed at a negative y inside a clipping Fixed; the
            // Fixed shrinks with it, so only the pulled-down part is drawn.
            let fixed = gtk::Fixed::new();
            fixed.set_overflow(gtk::Overflow::Hidden);
            fixed.set_halign(halign);
            fixed.set_valign(valign);
            fixed.set_margin_top(margin_top);
            fixed.put(&panel, 0.0, 0.0);
            root.append(&fixed);
            Some(fixed)
        } else {
            panel.set_halign(halign);
            panel.set_valign(valign);
            panel.set_margin_top(margin_top);
            // Centered panels need the full height to center within.
            panel.set_vexpand(valign != gtk::Align::Start);
            root.append(&panel);
            None
        };
        win.set_child(Some(&root));

        let p = Rc::new(Popup {
            win,
            panel,
            open: Cell::new(false),
            on_open: RefCell::new(None),
            reveal,
            progress: Cell::new(0.0),
            drag_from: Cell::new(0.0),
            anim: RefCell::new(None),
            through: Cell::new(false),
            pulling: Cell::new(false),
            on_pull_end: RefCell::new(None),
        });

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

        if pull_down {
            // Keep the pull-down surface mapped at all times, transparent and
            // click-through while closed. Mapping a new surface mid-drag would
            // steal the pointer from the top bar and break the pull.
            let weak = Rc::downgrade(&p);
            p.win.connect_map(move |w| {
                let Some(p) = weak.upgrade() else { return };
                p.set_click_through(true);
                p.set_progress(p.progress.get()); // start fully tucked away
                // Re-assert click-through after every layout, in case anything
                // resets the input region while the sheet resizes.
                if let Some(surface) = w.surface() {
                    let weak = Rc::downgrade(&p);
                    surface.connect_layout(move |s, _, _| {
                        if weak.upgrade().map(|p| p.through.get()).unwrap_or(false) {
                            s.set_input_region(&gtk::cairo::Region::create());
                        }
                    });
                }
            });
            p.set_progress(0.0);
            p.win.present();
        }
        p
    }

    pub fn set_on_open(&self, f: impl Fn() + 'static) {
        *self.on_open.borrow_mut() = Some(Box::new(f));
    }

    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    /// Fill the panel with fresh contents.
    fn refresh_contents(&self) {
        crate::debug("popup: refreshing contents");
        if let Some(f) = self.on_open.borrow().as_ref() {
            f();
        }
        self.panel.add_css_class("open");
    }

    /// Start taking clicks and keys (pull-down: once it is really open).
    fn grab_input(&self) {
        self.set_click_through(false);
        self.win.set_keyboard_mode(KeyboardMode::Exclusive);
    }

    pub fn show(self: &Rc<Self>) {
        if self.open.replace(true) {
            return;
        }
        self.refresh_contents();
        if self.reveal.is_some() {
            self.grab_input();
            self.animate_to(1.0, false);
        } else {
            self.win.set_keyboard_mode(KeyboardMode::Exclusive);
            self.win.present();
            crate::debug(&format!("popup: presented, mapped={}", self.win.is_mapped()));
        }
    }

    pub fn hide(self: &Rc<Self>) {
        if !self.open.replace(false) {
            return;
        }
        self.panel.remove_css_class("open");
        self.win.set_keyboard_mode(KeyboardMode::None);
        if self.reveal.is_some() {
            // Slide back up and become click-through again.
            self.set_click_through(true);
            self.animate_to(0.0, false);
        } else {
            // Unmap now; Hyprland plays the layersOut animation.
            self.win.set_visible(false);
        }
    }

    pub fn toggle(self: &Rc<Self>) {
        if self.is_open() {
            self.hide()
        } else {
            self.show()
        }
    }

    // ------------------------------------------------------------ pull-down

    fn panel_height(&self) -> f64 {
        let (_, nat_w, _, _) = self.panel.measure(gtk::Orientation::Horizontal, -1);
        let (_, nat_h, _, _) = self.panel.measure(gtk::Orientation::Vertical, nat_w);
        nat_h.max(1) as f64
    }

    fn set_progress(&self, p: f64) {
        let p = p.clamp(0.0, 1.0);
        self.progress.set(p);
        if let Some(fixed) = &self.reveal {
            // Fully tucked away means not drawn at all, whatever its size is.
            fixed.set_visible(p > 0.0);
            let h = self.panel_height();
            fixed.move_(&self.panel, 0.0, -(1.0 - p) * h);
        }
    }

    fn stop_animation(&self) {
        if let Some(id) = self.anim.borrow_mut().take() {
            id.remove();
        }
    }

    fn animate_to(self: &Rc<Self>, target: f64, unmap_when_done: bool) {
        // Pull-down surfaces stay mapped; only plain popups ever unmap here.
        let unmap_when_done = unmap_when_done && self.reveal.is_none();
        self.stop_animation();
        let start = self.progress.get();
        let duration = (SLIDE_MS * (target - start).abs()).max(90.0) / 1000.0;
        let t0 = Instant::now();
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local(Duration::from_millis(12), move || {
            let Some(p) = weak.upgrade() else { return glib::ControlFlow::Break };
            let t = (t0.elapsed().as_secs_f64() / duration).min(1.0);
            // Nava standard curve, approximated: fast out, soft landing.
            let eased = 1.0 - (1.0 - t).powi(3);
            p.set_progress(start + (target - start) * eased);
            if t >= 1.0 {
                p.anim.borrow_mut().take();
                if unmap_when_done && !p.open.get() {
                    p.win.set_visible(false);
                }
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        *self.anim.borrow_mut() = Some(id);
    }

    /// A drag on the top bar started pulling this panel.
    ///
    /// The sheet stays click-through during the pull so the bar's stretched
    /// surface keeps pointer focus all the way to release.
    pub fn drag_begin(self: &Rc<Self>) {
        if self.reveal.is_none() {
            self.show();
            return;
        }
        self.stop_animation();
        if !self.open.replace(true) {
            self.refresh_contents();
        }
        self.drag_from.set(self.progress.get());
        self.pulling.set(true);
    }

    /// `dy`: pixels dragged since the drag began (down is positive).
    pub fn drag_update(&self, dy: f64) {
        if self.reveal.is_none() || !self.open.get() || !self.pulling.get() {
            return;
        }
        self.set_progress(self.drag_from.get() + dy / self.panel_height());
    }

    pub fn set_on_pull_end(&self, f: impl Fn() + 'static) {
        *self.on_pull_end.borrow_mut() = Some(Box::new(f));
    }

    /// Hold the sheet part-way down, as if mid-drag (used by the UI test).
    pub fn peek(self: &Rc<Self>, fraction: f64) {
        self.drag_begin();
        self.drag_update((fraction - self.drag_from.get()) * self.panel_height());
        self.pulling.set(false);
    }

    /// Released: snap open if pulled far enough, otherwise slide back up.
    pub fn drag_end(self: &Rc<Self>) {
        if self.reveal.is_none() || !self.open.get() || !self.pulling.replace(false) {
            return;
        }
        if let Some(f) = self.on_pull_end.borrow().as_ref() {
            f();
        }
        if self.progress.get() >= SNAP_OPEN {
            self.grab_input();
            self.animate_to(1.0, false);
        } else {
            self.hide();
        }
    }

    /// Make the surface ignore (or accept) pointer input.
    fn set_click_through(&self, through: bool) {
        self.through.set(through);
        let Some(surface) = self.win.surface() else { return };
        let region = if through {
            gtk::cairo::Region::create()
        } else {
            gtk::cairo::Region::create_rectangle(&gtk::cairo::RectangleInt::new(0, 0, 16384, 16384))
        };
        surface.set_input_region(&region);
    }
}
