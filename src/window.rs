//! The see-through window: carousel, key hints, keyboard and mouse.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use crate::apps::{self, App};
use crate::carousel::Carousel;
use crate::config::Config;
use crate::i18n::T;
use crate::preferences;

/// How long the window may lose the focus before closing: it can be away for a moment.
const FOCUS_GRACE: Duration = Duration::from_millis(200);

/// What the window and its preferences share.
pub struct State {
    pub window: adw::ApplicationWindow,
    pub config: Config,
    pub apps: Vec<App>,
    carousel: Carousel,
    pages: gtk::Stack,
}

impl State {
    /// Shows the applications the user wants to see.
    pub fn refresh(&self) {
        let shown: Vec<_> = self.apps.iter().filter(|app| app.is_shown(&self.config)).cloned().collect();
        self.pages.set_visible_child_name(if shown.is_empty() { "empty" } else { "carousel" });
        self.carousel.show(shown);
    }

    pub fn report(&self, title: &str, result: Result<(), glib::Error>) -> bool {
        let Err(error) = result else { return true };
        let alert = adw::AlertDialog::new(Some(title), Some(error.message()));
        alert.add_response("close", &capitalised(T.close));
        alert.present(Some(&self.window));
        false
    }

    fn launch(&self, app: &App) {
        let action = self.config.action(&app.id);
        let display = WidgetExt::display(&self.window);
        if self.report(T.launch_failed, app.launch(action.as_deref(), &display)) {
            self.window.close();
        }
    }
}

pub fn open(application: &adw::Application) {
    let state = Rc::new_cyclic(|weak: &std::rc::Weak<State>| {
        let weak = weak.clone();
        State {
            window: adw::ApplicationWindow::builder()
                .application(application)
                .title(T.title)
                .css_classes(["carousel"])
                .build(),
            config: Config::load(),
            apps: apps::installed(),
            carousel: Carousel::new(move |app| {
                if let Some(state) = weak.upgrade() {
                    state.launch(app);
                }
            }),
            pages: gtk::Stack::builder().vexpand(true).build(),
        }
    });

    let empty = gtk::Box::builder()
        .css_classes(["hints"])
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .build();
    empty.append(&gtk::Label::builder().label(T.nothing_shown).css_classes(["notice"]).build());
    state.pages.add_named(&state.carousel, Some("carousel"));
    state.pages.add_named(&empty, Some("empty"));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&state.pages);
    content.append(&hints());
    state.window.set_content(Some(&content));

    cover_the_screen(&state.window);
    listen_to_keys(&state);
    listen_to_mouse(&state, &content);
    state.refresh();
    state.window.present();
}

/// Draws over the whole screen, above bars and other windows, where the compositor allows it (layer
/// shell: Hyprland, Sway, KDE Plasma…); elsewhere (GNOME, X11) as a maximized window.
fn cover_the_screen(window: &adw::ApplicationWindow) {
    // The library complains when asked under X11.
    let wayland = WidgetExt::display(window).backend().is_wayland();
    if !wayland || !gtk4_layer_shell::is_supported() {
        // Not full screen: GNOME would then paint black behind the window.
        window.maximize();
        close_when_left(window);
        return;
    }
    window.init_layer_shell();
    window.set_namespace(Some("game-carousel"));
    window.set_layer(Layer::Overlay);
    for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
        window.set_anchor(edge, true);
    }
    // Over the bars too, instead of next to them.
    window.set_exclusive_zone(-1);
    // The keyboard stays here until the layer closes: no focus to watch.
    window.set_keyboard_mode(KeyboardMode::Exclusive);
}

fn hints() -> gtk::Box {
    let hints = gtk::Box::builder()
        .spacing(10)
        .halign(gtk::Align::Center)
        .margin_bottom(48)
        .css_classes(["hints"])
        .build();
    let preferences = T.preferences.to_lowercase();
    for (key, effect) in
        [("←  →", T.choose), (T.enter, T.launch), ("P", preferences.as_str()), (T.escape, T.close)]
    {
        hints.append(&gtk::Label::builder().label(key).css_classes(["key"]).build());
        hints.append(&gtk::Label::builder().label(effect).margin_end(22).build());
    }
    hints
}

fn listen_to_keys(state: &Rc<State>) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let shared = state.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if shared.window.visible_dialog().is_some() {
            return glib::Propagation::Proceed;
        }
        match key {
            gdk::Key::Escape => shared.window.close(),
            gdk::Key::Left | gdk::Key::KP_Left => shared.carousel.turn(-1),
            gdk::Key::Right | gdk::Key::KP_Right => shared.carousel.turn(1),
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::space => {
                if let Some(app) = shared.carousel.selected() {
                    shared.launch(&app);
                }
            }
            gdk::Key::p | gdk::Key::P => preferences::open(&shared),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    state.window.add_controller(keys);
}

fn listen_to_mouse(state: &Rc<State>, content: &gtk::Box) {
    let wheel = gtk::EventControllerScroll::new(
        gtk::EventControllerScrollFlags::BOTH_AXES | gtk::EventControllerScrollFlags::DISCRETE,
    );
    let shared = state.clone();
    wheel.connect_scroll(move |_, dx, dy| {
        let way = if dx != 0.0 { dx } else { dy };
        if way != 0.0 {
            shared.carousel.turn(way.signum() as i64);
        }
        glib::Propagation::Stop
    });
    content.add_controller(wheel);

    // A click next to the tiles closes the carousel.
    let click = gtk::GestureClick::new();
    let window = state.window.downgrade();
    click.connect_released(move |_, _, _, _| {
        if let Some(window) = window.upgrade() {
            window.close();
        }
    });
    content.add_controller(click);
}

/// Closes the window when the user goes to another one, as a menu does.
fn close_when_left(window: &adw::ApplicationWindow) {
    let was_active = Cell::new(false);
    window.connect_is_active_notify(move |window| {
        if window.is_active() {
            was_active.set(true);
        } else if was_active.get() {
            let window = window.downgrade();
            glib::timeout_add_local_once(FOCUS_GRACE, move || {
                if let Some(window) = window.upgrade()
                    && window.is_visible()
                    && !window.is_active()
                {
                    window.close();
                }
            });
        }
    });
}

fn capitalised(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}
