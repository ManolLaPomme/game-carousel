//! What the user chose: `~/.config/game-carousel/config.ini`, one section per application.

use std::path::PathBuf;

use gtk::glib;

const VISIBLE: &str = "visible";
const ACTION: &str = "action";
/// Section about the carousel itself.
const CAROUSEL: &str = "carousel";
const ORDER: &str = "order";
const LAST: &str = "last";
const BLUR: &str = "blur";
const STYLE: &str = "style";

/// How the carousel looks.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Style {
    /// Slanted cards with the pictures of the games.
    #[default]
    Cards,
    /// Icons in a row.
    Icons,
}

impl Style {
    pub const ALL: [Self; 2] = [Self::Cards, Self::Icons];

    fn code(self) -> &'static str {
        match self {
            Self::Cards => "cards",
            Self::Icons => "icons",
        }
    }
}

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
            // What follows the mistake is not read, and would be lost when saving: keep a copy.
            let copy = path.with_extension("ini.broken");
            glib::g_warning!("game-carousel", "{}: {error} (copy: {})", path.display(), copy.display());
            let _ = std::fs::copy(&path, copy);
        }
        Self { path, file }
    }

    /// Shown or hidden by the user; `None` if never chosen.
    pub fn visible(&self, id: &str) -> Option<bool> {
        self.file.boolean(&section(id), VISIBLE).ok()
    }

    pub fn set_visible(&self, id: &str, visible: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(&section(id), VISIBLE, visible);
        self.save()
    }

    /// Desktop action to use instead of opening the application normally.
    pub fn action(&self, id: &str) -> Option<String> {
        self.file.string(&section(id), ACTION).ok().map(Into::into)
    }

    pub fn set_action(&self, id: &str, action: Option<&str>) -> Result<(), glib::Error> {
        match action {
            Some(action) => self.file.set_string(&section(id), ACTION, action),
            // The key may well not be there: nothing to remove then.
            None => drop(self.file.remove_key(&section(id), ACTION)),
        }
        self.save()
    }

    /// Identifiers of the applications, in the order chosen by the user.
    pub fn order(&self) -> Vec<String> {
        let order = self.file.string_list(CAROUSEL, ORDER);
        order.map(|ids| ids.iter().map(|id| id.to_string()).collect()).unwrap_or_default()
    }

    pub fn set_order(&self, ids: &[&str]) -> Result<(), glib::Error> {
        // A list, as g_key_file_get_string_list() reads it.
        let list: String = ids.iter().map(|id| id.replace('\\', r"\\").replace(';', r"\;") + ";").collect();
        self.file.set_value(CAROUSEL, ORDER, &list);
        self.save()
    }

    /// The last application launched.
    pub fn last(&self) -> Option<String> {
        self.file.string(CAROUSEL, LAST).ok().map(Into::into)
    }

    pub fn set_last(&self, id: &str) -> Result<(), glib::Error> {
        self.file.set_string(CAROUSEL, LAST, id);
        self.save()
    }

    /// Whether to blur what is behind the carousel.
    pub fn blur(&self) -> bool {
        self.file.boolean(CAROUSEL, BLUR).unwrap_or(false)
    }

    pub fn set_blur(&self, blur: bool) -> Result<(), glib::Error> {
        self.file.set_boolean(CAROUSEL, BLUR, blur);
        self.save()
    }

    pub fn style(&self) -> Style {
        let code = self.file.string(CAROUSEL, STYLE).unwrap_or_default();
        Style::ALL.into_iter().find(|style| style.code() == code).unwrap_or_default()
    }

    pub fn set_style(&self, style: Style) -> Result<(), glib::Error> {
        self.file.set_string(CAROUSEL, STYLE, style.code());
        self.save()
    }

    fn save(&self) -> Result<(), glib::Error> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|e| glib::Error::new(glib::FileError::Failed, &e.to_string()))?;
        }
        // A link must stay one: write to the file it leads to.
        self.file.save_to_file(self.path.canonicalize().as_ref().unwrap_or(&self.path))
    }
}

/// Section of an application: brackets are not allowed there.
fn section(id: &str) -> String {
    id.replace('[', "%5B").replace(']', "%5D")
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
    fn a_mistake_in_the_file_loses_nothing() {
        const TEXT: &str = "[a.desktop]\nvisible=true\nmistake\n[b.desktop]\nvisible=false\n";
        let path = temporary("broken");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, TEXT).unwrap();
        Config::load_from(path.clone()).set_visible("c.desktop", true).unwrap();
        assert_eq!(std::fs::read_to_string(path.with_extension("ini.broken")).unwrap(), TEXT);
        assert_eq!(Config::load_from(path).visible("c.desktop"), Some(true));
    }

    #[test]
    fn any_identifier_can_be_saved() {
        let path = temporary("brackets");
        Config::load_from(path.clone()).set_visible("[PROTOTYPE].desktop", true).unwrap();
        Config::load_from(path.clone()).set_order(&["[PROTOTYPE].desktop", "a;b.desktop"]).unwrap();
        let config = Config::load_from(path);
        assert_eq!(config.visible("[PROTOTYPE].desktop"), Some(true));
        assert_eq!(config.order(), ["[PROTOTYPE].desktop", "a;b.desktop"]);
    }

    #[test]
    fn a_link_stays_a_link() {
        let path = temporary("link");
        let real = path.with_file_name("elsewhere.ini");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&real, "").unwrap();
        std::os::unix::fs::symlink(&real, &path).unwrap();
        Config::load_from(path.clone()).set_last("a.desktop").unwrap();
        assert!(path.is_symlink());
        assert_eq!(Config::load_from(real).last().as_deref(), Some("a.desktop"));
    }
}
