//! Installed applications, found through their desktop files, and games installed by Steam.

use std::path::PathBuf;

use gio_unix::DesktopAppInfo;
use gtk::prelude::*;
use gtk::{gdk, gdk_pixbuf, gio, glib};

use crate::config::Config;
use crate::{APP_ID, launchers, steam};

/// Prefix of the variables a package can set to give back to launched programs the environment
/// its wrapper changed: `GAME_CAROUSEL_RESTORE_XDG_DATA_DIRS=…` (empty: variable to remove).
const RESTORE: &str = "GAME_CAROUSEL_RESTORE_";

#[derive(Clone)]
pub struct App {
    pub id: String,
    pub name: String,
    /// What to launch: the application itself, or Steam for one of its games.
    info: DesktopAppInfo,
    game: Option<SteamGame>,
}

#[derive(Clone)]
struct SteamGame {
    number: u32,
    pictures: Pictures<PathBuf>,
}

/// Pictures of a game: files, then what they contain.
#[derive(Clone)]
pub struct Pictures<T> {
    pub cover: Option<T>,
    pub wide: Option<T>,
    pub logo: Option<T>,
}

impl<T> Default for Pictures<T> {
    fn default() -> Self {
        Self { cover: None, wide: None, logo: None }
    }
}

impl App {
    fn new(info: DesktopAppInfo) -> Option<Self> {
        let id = info.id()?.to_string();
        (info.should_show() && id != format!("{APP_ID}.desktop")).then(|| Self {
            id,
            name: info.display_name().to_string(),
            info,
            game: None,
        })
    }

    fn from_steam(steam: &Self, game: steam::Game) -> Self {
        Self {
            id: format!("steam-{}", game.number),
            name: game.name,
            info: steam.info.clone(),
            game: Some(SteamGame {
                number: game.number,
                pictures: Pictures { cover: Some(game.cover), wide: game.wide, logo: game.logo },
            }),
        }
    }

    pub fn is_game(&self) -> bool {
        self.game.is_some()
            || self.info.categories().is_some_and(|all| all.split(';').any(|category| category == "Game"))
    }

    pub fn is_launcher(&self) -> bool {
        launchers::rank(&self.id).is_some()
    }

    pub fn is_shown(&self, config: &Config) -> bool {
        config.visible(&self.id).unwrap_or_else(|| self.is_launcher())
    }

    /// Ways to start it that the application declares itself: (identifier, displayed name).
    pub fn actions(&self) -> Vec<(String, String)> {
        if self.game.is_some() {
            return vec![];
        }
        let actions = self.info.list_actions();
        actions.iter().map(|action| (action.to_string(), self.info.action_name(action).to_string())).collect()
    }

    /// Files of the pictures it has: none, except for games.
    pub fn pictures(&self) -> Pictures<PathBuf> {
        self.game.as_ref().map(|game| game.pictures.clone()).unwrap_or_default()
    }

    /// Its icon, to be drawn at up to this size.
    pub fn icon_paintable(&self, size: i32, display: &gdk::Display) -> gdk::Paintable {
        let icon = self.info.icon().unwrap_or_else(|| gio::ThemedIcon::new("applications-games").upcast());
        let theme = gtk::IconTheme::for_display(display);
        let flags = gtk::IconLookupFlags::empty();
        theme.lookup_by_gicon(&icon, size, 1, gtk::TextDirection::None, flags).upcast()
    }

    pub fn icon(&self, size: i32) -> gtk::Image {
        let cover = self.pictures().cover.and_then(|cover| square(&cover, size));
        let image = match (cover, self.info.icon()) {
            (Some(cover), _) => {
                let image = gtk::Image::from_paintable(Some(&cover));
                image.add_css_class("cover");
                image.set_overflow(gtk::Overflow::Hidden);
                image
            }
            (None, Some(icon)) => gtk::Image::from_gicon(&icon),
            (None, None) => gtk::Image::from_icon_name("applications-games"),
        };
        image.set_pixel_size(size);
        // No larger than the picture, for its corners to be rounded.
        image.set_halign(gtk::Align::Center);
        image.set_valign(gtk::Align::Center);
        image
    }

    pub fn launch(&self, action: Option<&str>, display: &gdk::Display) -> Result<(), glib::Error> {
        let context = display.app_launch_context();
        for (name, value) in std::env::vars_os() {
            let Some(original) = name.to_str().and_then(|name| name.strip_prefix(RESTORE)) else { continue };
            context.unsetenv(&name);
            if value.is_empty() {
                context.unsetenv(original);
            } else {
                context.setenv(original, &value);
            }
        }
        if let Some(game) = &self.game {
            // Not its steam:// address, with which Steam also opens its library. GIO hands these
            // options over as they are, in place of the addresses the desktop file accepts.
            return self
                .info
                .launch_uris(&["-silent", "-applaunch", &game.number.to_string()], Some(&context));
        }
        match action {
            // An action removed by an update of the application must not prevent it from opening.
            Some(action) if self.info.list_actions().iter().any(|known| known == action) => {
                // GIO does not tell whether it worked.
                self.info.launch_action(action, Some(&context));
                Ok(())
            }
            _ => self.info.launch(&[], Some(&context)),
        }
    }
}

/// The upper part of a portrait picture, where the subject and often the title are.
fn square(picture: &std::path::Path, size: i32) -> Option<gdk::Texture> {
    // Twice the size, for the screens with a scale of 2.
    let picture = gdk_pixbuf::Pixbuf::from_file_at_scale(picture, 2 * size, -1, true).ok()?;
    let side = picture.width().min(picture.height());
    let top = (picture.height() - side) / 5;
    Some(gdk::Texture::for_pixbuf(&picture.new_subpixbuf(0, top, side, side)))
}

/// Every application to be seen in a menu and every Steam game: known launchers first, then by name.
pub fn installed() -> Vec<App> {
    let mut apps: Vec<_> =
        gio::AppInfo::all().into_iter().filter_map(|info| App::new(info.downcast().ok()?)).collect();
    add_steam_games(&mut apps);
    tell_flatpaks_apart(&mut apps);
    apps.sort_by_cached_key(|app| (launchers::rank(&app.id).unwrap_or(usize::MAX), app.name.to_lowercase()));
    apps
}

fn add_steam_games(apps: &mut Vec<App>) {
    let Some(steam) = apps.iter().find(|app| launchers::STEAM.contains(&app.id.as_str())).cloned() else {
        return;
    };
    let commands: Vec<_> = apps.iter().filter_map(|app| app.info.commandline()).collect();
    let games = steam::games(&steam.id).into_iter().map(|game| App::from_steam(&steam, game));
    // Not twice those the user already has a shortcut for.
    apps.extend(games.filter(|app| {
        let address =
            app.game.as_ref().map_or(String::new(), |game| format!("steam://rungameid/{}", game.number));
        !commands
            .iter()
            .any(|command| command.to_string_lossy().split_whitespace().any(|word| word == address))
    }));
}

/// The same application can be installed twice, as a Flatpak and otherwise.
fn tell_flatpaks_apart(apps: &mut [App]) {
    let names: Vec<_> = apps.iter().map(|app| app.name.clone()).collect();
    for app in apps {
        if app.game.is_none()
            && app.info.has_key("X-Flatpak")
            && names.iter().filter(|name| **name == app.name).count() > 1
        {
            app.name.push_str(" (Flatpak)");
        }
    }
}

/// The applications to show, in the order chosen by the user; the others come last.
pub fn shown(apps: &[App], config: &Config) -> Vec<App> {
    let order = config.order();
    let mut shown: Vec<_> = apps.iter().filter(|app| app.is_shown(config)).cloned().collect();
    shown.sort_by_key(|app| order.iter().position(|id| *id == app.id).unwrap_or(usize::MAX));
    shown
}
