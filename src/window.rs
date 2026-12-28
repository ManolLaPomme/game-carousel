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

/// Name of the page with the carousel; the others are named after their message.
const CAROUSEL: &str = "carousel";

/// How long the window may lose the focus before closing: it can be away for a moment.
const FOCUS_GRACE: Duration = Duration::from_millis(200);

/// How long GNOME takes to open a window: 150 ms, and a few images to start.
const OPENING: Duration = Duration::from_millis(200);

/// How long to wait for the focus before showing the window without it.
const NO_FOCUS: Duration = Duration::from_secs(1);

/// What the window and its preferences share.
pub struct State {
    pub window: adw::ApplicationWindow,
    pub config: Config,
    pub apps: Vec<App>,
    carousel: Carousel,
    pages: gtk::Stack,
    /// Keys of no use when there is nothing to choose.
    choice_hints: gtk::Box,
}

impl State {
    /// Shows the applications the user wants to see, the way they want.
    pub fn refresh(&self) {
        let shown = apps::shown(&self.apps, &self.config);
        let any = self.apps.iter().any(|app| app.is_launcher() || app.is_game());
        self.choice_hints.set_visible(!shown.is_empty());
        self.pages.set_visible_child_name(match (shown.is_empty(), any) {
            (false, _) => CAROUSEL,
            (true, true) => T.all_hidden,
            (true, false) => T.none_found,
        });
        self.carousel.show(shown);
        if self.config.blur() {
            self.window.add_css_class("blurred");
        } else {
            self.window.remove_css_class("blurred");
        }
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
            // Only a convenience: not worth an alert.
            if let Err(error) = self.config.set_last(&app.id) {
                glib::g_warning!("game-carousel", "{error}");
            }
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
            choice_hints: hints(&[("←  →", T.choose), (T.enter, T.launch)]),
        }
    });

    state.pages.add_named(&state.carousel, Some(CAROUSEL));
    for message in [T.all_hidden, T.none_found] {
        let notice = gtk::Box::builder()
            .css_classes(["hints"])
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        notice.append(&gtk::Label::builder().label(message).wrap(true).css_classes(["notice"]).build());
        state.pages.add_named(&notice, Some(message));
    }

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&state.pages);
    let bar = gtk::Box::builder()
        .halign(gtk::Align::Center)
        .margin_top(24)
        .margin_bottom(40)
        .css_classes(["hints"])
        .build();
    bar.append(&state.choice_hints);
    bar.append(&hints(&[("P", &T.preferences.to_lowercase()), (T.escape, T.close)]));
    content.append(&bar);
    state.window.set_content(Some(&content));

    cover_the_screen(&state.window);
    listen_to_keys(&state);
    listen_to_mouse(&state, &content);
    state.refresh();
    if let Some(last) = state.config.last() {
        state.carousel.select(&last);
    }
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
        hide_animations(window);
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

/// GNOME makes every window grow when it opens and shrink when it closes, and the blurred background
/// with it, which shows its edges. No window can refuse: this one shows nothing in the meantime.
fn hide_animations(window: &adw::ApplicationWindow) {
    if !gtk::Settings::for_display(&WidgetExt::display(window)).is_gtk_enable_animations() {
        return;
    }
    window.add_css_class("away");
    let show_after = |window: &adw::ApplicationWindow, delay| {
        let window = window.downgrade();
        glib::timeout_add_local_once(delay, move || {
            if let Some(window) = window.upgrade().filter(|window| !window.has_css_class("closing")) {
                window.remove_css_class("away");
            }
        });
    };
    // GNOME gives the focus to a new window as it starts to show it. It could refuse to.
    window.connect_is_active_notify(move |window| show_after(window, OPENING));
    window.connect_map(move |window| show_after(window, NO_FOCUS));
    let closing = Cell::new(false);
    window.connect_close_request(move |window| {
        if !closing.replace(true) {
            window.add_css_class("away");
            window.add_css_class("closing");
            after_an_image(window, |window| window.destroy());
            // No image comes when the window is not on the screen, but on another workspace.
            let window = window.downgrade();
            glib::timeout_add_local_once(FOCUS_GRACE, move || {
                if let Some(window) = window.upgrade() {
                    window.destroy();
                }
            });
        }
        glib::Propagation::Stop
    });
}

/// Waits until the window has been drawn as it is now, and the desktop has shown it.
fn after_an_image(window: &adw::ApplicationWindow, then: impl Fn(&adw::ApplicationWindow) + 'static) {
    let images = Cell::new(0);
    window.add_tick_callback(move |window, _| {
        // Called before each image, and the next one only comes once the desktop has shown the last.
        if images.replace(images.get() + 1) == 0 {
            window.queue_draw();
            return glib::ControlFlow::Continue;
        }
        then(window);
        glib::ControlFlow::Break
    });
}

fn hints(keys: &[(&str, &str)]) -> gtk::Box {
    let hints = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    for (key, effect) in keys {
        hints.append(&gtk::Label::builder().label(*key).css_classes(["key"]).build());
        hints.append(&gtk::Label::builder().label(*effect).margin_end(12).build());
    }
    hints
}

fn listen_to_keys(state: &Rc<State>) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let shared = state.clone();
    keys.connect_key_pressed(move |_, key, code, _| {
        if shared.window.visible_dialog().is_some() {
            return glib::Propagation::Proceed;
        }
        match key {
            gdk::Key::Escape => shared.window.close(),
            gdk::Key::Left | gdk::Key::KP_Left => shared.carousel.turn(-1),
            gdk::Key::Right | gdk::Key::KP_Right => shared.carousel.turn(1),
            gdk::Key::Return | gdk::Key::KP_Enter => {
                if let Some(app) = shared.carousel.selected() {
                    shared.launch(&app);
                }
            }
            gdk::Key::p | gdk::Key::P => preferences::open(&shared),
            _ if is_p_elsewhere(&shared.window, key, code) => preferences::open(&shared),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    state.window.add_controller(keys);
}

/// Whether this key, which types a letter of another alphabet, is the P one in a Latin layout.
fn is_p_elsewhere(window: &adw::ApplicationWindow, key: gdk::Key, code: u32) -> bool {
    key.to_unicode().is_some_and(|letter| !letter.is_ascii())
        && WidgetExt::display(window)
            .map_keyval(gdk::Key::p)
            .is_some_and(|keys| keys.iter().any(|key| key.keycode() == code))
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
