//! Game Carousel: pick a game launcher from a see-through carousel, with the keyboard.

mod apps;
mod card;
mod carousel;
mod colour;
mod config;
mod i18n;
mod launchers;
mod layout;
mod preferences;
mod steam;
mod window;

use adw::prelude::*;
use gtk::{gdk, glib};

pub const APP_ID: &str = "io.github.manollapomme.GameCarousel";

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| {
        let style = gtk::CssProvider::new();
        style.load_from_string(include_str!("style.css"));
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &style,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
    // Starting the program again (same keyboard shortcut) closes the carousel.
    app.connect_activate(|app| match app.active_window() {
        Some(open) => open.close(),
        None => window::open(app),
    });
    app.run()
}
