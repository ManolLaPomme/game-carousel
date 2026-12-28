//! Games installed by Steam, found in its own folders: Steam gives them no entry in the applications menu.

use std::path::{Path, PathBuf};

use gtk::glib;

#[derive(Debug, PartialEq)]
pub struct Game {
    pub number: u32,
    pub name: String,
    /// Portrait picture of the game.
    pub cover: PathBuf,
    /// Landscape one, without the name of the game when there is a logo.
    pub wide: Option<PathBuf>,
    pub logo: Option<PathBuf>,
}

/// Games installed by the Steam that has this desktop file ID.
pub fn games(desktop_id: &str) -> Vec<Game> {
    let home = glib::home_dir();
    let folders = if desktop_id == "com.valvesoftware.Steam.desktop" {
        vec![home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam")]
    } else {
        vec![glib::user_data_dir().join("Steam"), home.join(".steam/steam")]
    };
    folders.iter().find(|folder| folder.join("steamapps").is_dir()).map_or(vec![], |folder| games_in(folder))
}

fn games_in(steam: &Path) -> Vec<Game> {
    let mut libraries = vec![steam.to_path_buf()];
    if let Ok(list) = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
        libraries.extend(list.lines().filter_map(|line| value(line, "path")).map(PathBuf::from));
    }
    let mut games: Vec<_> = libraries
        .iter()
        .filter_map(|library| library.join("steamapps").read_dir().ok())
        .flat_map(|files| files.flatten().map(|file| file.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "acf"))
        .filter_map(|manifest| game(steam, &std::fs::read_to_string(manifest).ok()?))
        .collect();
    // The main library is also in the list.
    games.sort_by_key(|game| game.number);
    games.dedup_by_key(|game| game.number);
    games
}

fn game(steam: &Path, manifest: &str) -> Option<Game> {
    const INSTALLED: u32 = 4;
    let find = |key| manifest.lines().find_map(|line| value(line, key));
    let state: u32 = find("StateFlags")?.parse().ok()?;
    let number = find("appid")?.parse().ok()?;
    // Only games have a cover: this leaves out Proton and the other tools.
    (state & INSTALLED != 0).then_some(())?;
    let cover = picture(steam, number, &["library_600x900.jpg", "library_capsule.jpg"])?;
    let logo = picture(steam, number, &["logo.png"]);
    let hero = logo.as_ref().and_then(|_| picture(steam, number, &["library_hero.jpg"]));
    // The name is written on the other landscape pictures: no logo over them.
    let logo = logo.filter(|_| hero.is_some());
    let wide = hero.or_else(|| picture(steam, number, &["library_header.jpg", "header.jpg"]));
    Some(Game { number, name: find("name")?, cover, wide, logo })
}

/// The first of these pictures that Steam has for a game.
fn picture(steam: &Path, number: u32, names: &[&str]) -> Option<PathBuf> {
    let folder = steam.join("appcache/librarycache").join(number.to_string());
    // Either there, or each in a folder of its own.
    let inside = folder.read_dir().ok()?.flatten().map(|entry| entry.path());
    let places: Vec<_> = std::iter::once(folder).chain(inside).collect();
    names.iter().find_map(|name| places.iter().map(|place| place.join(name)).find(|path| path.is_file()))
}

/// The value of a line `"key"  "value"` of a Steam file.
fn value(line: &str, key: &str) -> Option<String> {
    let rest = line.trim().strip_prefix('"')?.strip_prefix(key)?.strip_prefix('"')?;
    let value = rest.trim().strip_prefix('"')?.strip_suffix('"')?;
    Some(value.replace("\\\"", "\"").replace("\\\\", "\\"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_games_are_found_in_every_library_without_the_tools() {
        let root = std::env::temp_dir().join(format!("game-carousel-steam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (steam, other) = (root.join("Steam"), root.join("other"));
        let write = |path: PathBuf, text: String| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let install = |library: &Path, number: u32, name: &str, state: u32| {
            let manifest = format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{number}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{state}\"\n}}"
            );
            write(library.join(format!("steamapps/appmanifest_{number}.acf")), manifest);
        };
        let cache = steam.join("appcache/librarycache");
        let list = format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}",
            steam.display(),
            other.display()
        );
        write(steam.join("steamapps/libraryfolders.vdf"), list);
        install(&steam, 10, "First", 4);
        write(cache.join("10/library_600x900.jpg"), String::new());
        install(&other, 20, r#"The \"Second\""#, 6);
        write(cache.join("20/0123abcd/library_capsule.jpg"), String::new());
        install(&steam, 30, "A tool", 4);
        install(&steam, 40, "Being downloaded", 1026);
        write(cache.join("40/library_600x900.jpg"), String::new());

        let games = games_in(&steam);
        let names: Vec<_> = games.iter().map(|game| (game.number, game.name.as_str())).collect();
        assert_eq!(names, [(10, "First"), (20, "The \"Second\"")]);
        assert_eq!(games[1].cover, cache.join("20/0123abcd/library_capsule.jpg"));
        assert_eq!(games_in(&root.join("nowhere")), []);

        // The large picture goes with the logo; without it, the one with the name.
        write(cache.join("10/library_hero.jpg"), String::new());
        write(cache.join("10/header.jpg"), String::new());
        let first = || games_in(&steam).remove(0);
        assert_eq!((first().wide, first().logo), (Some(cache.join("10/header.jpg")), None));
        write(cache.join("10/logo.png"), String::new());
        assert_eq!(first().wide, Some(cache.join("10/library_hero.jpg")));
        assert_eq!(first().logo, Some(cache.join("10/logo.png")));
    }
}
