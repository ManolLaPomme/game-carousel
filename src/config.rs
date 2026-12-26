//! What the user chose: `~/.config/game-carousel/config.ini`, one section per application.

use std::path::PathBuf;

use gtk::glib;

const VISIBLE: &str = "visible";
const ACTION: &str = "action";

pub struct Config {
    path: PathBuf,
    file: glib::KeyFile,
}

impl Config {
    pub fn load() -> Self {
        Self::load_from(glib::user_config_dir().join("game-carousel").join("config.ini"))
    }

    fn load_from(path: PathBuf) -> Self {
        let file = glib::KeyFile::new();
        if path.exists()
            && let Err(error) = file.load_from_file(&path, glib::KeyFileFlags::KEEP_COMMENTS)
        {
            glib::g_warning!("game-carousel", "{} ignored: {error}", path.display());
        }
        Self { path, file }
    }

    /// Shown or hidden by the user; `None` if never chosen.
    pub fn visible(&self, id: &str) -> Option<bool> {
        self.file.boolean(id, VISIBLE).ok()
    }

    pub fn set_visible(&self, id: &str, visible: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(id, VISIBLE, visible);
        self.save()
    }

    /// Desktop action to use instead of opening the application normally.
    pub fn action(&self, id: &str) -> Option<String> {
        self.file.string(id, ACTION).ok().map(Into::into)
    }

    pub fn set_action(&self, id: &str, action: Option<&str>) -> Result<(), glib::Error> {
        match action {
            Some(action) => self.file.set_string(id, ACTION, action),
            // The key may well not be there: nothing to remove then.
            None => drop(self.file.remove_key(id, ACTION)),
        }
        self.save()
    }

    fn save(&self) -> Result<(), glib::Error> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|e| glib::Error::new(glib::FileError::Failed, &e.to_string()))?;
        }
        self.file.save_to_file(&self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("game-carousel-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder.join("nested").join("config.ini")
    }

    #[test]
    fn choices_survive_a_reload() {
        let path = temporary("reload");
        let config = Config::load_from(path.clone());
        assert_eq!(config.visible("a.desktop"), None);
        config.set_visible("a.desktop", false).unwrap();
        config.set_action("a.desktop", Some("BigPicture")).unwrap();

        let config = Config::load_from(path);
        assert_eq!(config.visible("a.desktop"), Some(false));
        assert_eq!(config.action("a.desktop").as_deref(), Some("BigPicture"));
        config.set_action("a.desktop", None).unwrap();
        config.set_action("never-seen.desktop", None).unwrap();
        assert_eq!(config.action("a.desktop"), None);
        assert_eq!(config.visible("a.desktop"), Some(false));
    }

    #[test]
    fn an_unreadable_file_means_no_choice() {
        let path = temporary("broken");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "not an ini file").unwrap();
        assert_eq!(Config::load_from(path).visible("a.desktop"), None);
    }
}
