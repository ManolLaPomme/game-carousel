//! Installed applications, found through their desktop files.

use gio_unix::DesktopAppInfo;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use crate::config::Config;
use crate::{APP_ID, launchers};

/// Prefix of the variables a package can set to give back to launched programs the environment
/// its wrapper changed: `GAME_CAROUSEL_RESTORE_XDG_DATA_DIRS=…` (empty: variable to remove).
const RESTORE: &str = "GAME_CAROUSEL_RESTORE_";

#[derive(Clone)]
pub struct App {
    pub id: String,
    pub name: String,
    info: DesktopAppInfo,
}

impl App {
    fn new(info: DesktopAppInfo) -> Option<Self> {
        let id = info.id()?.to_string();
        (info.should_show() && id != format!("{APP_ID}.desktop")).then(|| Self {
            id,
            name: info.display_name().to_string(),
            info,
        })
    }

    pub fn is_game(&self) -> bool {
        self.info.categories().is_some_and(|all| all.split(';').any(|category| category == "Game"))
    }

    pub fn is_launcher(&self) -> bool {
        launchers::rank(&self.id).is_some()
    }

    pub fn is_shown(&self, config: &Config) -> bool {
        config.visible(&self.id).unwrap_or_else(|| self.is_launcher())
    }

    /// Ways to start it that the application declares itself: (identifier, displayed name).
    pub fn actions(&self) -> Vec<(String, String)> {
        let actions = self.info.list_actions();
        actions.iter().map(|action| (action.to_string(), self.info.action_name(action).to_string())).collect()
    }

    pub fn icon(&self, size: i32) -> gtk::Image {
        let image = match self.info.icon() {
            Some(icon) => gtk::Image::from_gicon(&icon),
            None => gtk::Image::from_icon_name("applications-games"),
        };
        image.set_pixel_size(size);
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
        match action {
            // An action removed by an update of the application must not prevent it from opening.
            Some(action) if self.info.list_actions().iter().any(|known| known == action) => {
                self.info.launch_action(action, Some(&context));
                Ok(())
            }
            _ => self.info.launch(&[], Some(&context)),
        }
    }
}

/// Every application to be seen in a menu: known launchers first, then by name.
pub fn installed() -> Vec<App> {
    let mut apps: Vec<_> =
        gio::AppInfo::all().into_iter().filter_map(|info| App::new(info.downcast().ok()?)).collect();
    apps.sort_by_cached_key(|app| (launchers::rank(&app.id).unwrap_or(usize::MAX), app.name.to_lowercase()));
    apps
}
