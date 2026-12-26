//! Texts in the user's language, English by default. To add a language, add a `Texts` and its code.

use std::sync::LazyLock;

use gtk::glib;

pub struct Texts {
    pub title: &'static str,
    pub choose: &'static str,
    pub enter: &'static str,
    pub launch: &'static str,
    pub preferences: &'static str,
    pub escape: &'static str,
    pub close: &'static str,
    pub nothing_shown: &'static str,
    pub launchers: &'static str,
    pub other_games: &'static str,
    pub added: &'static str,
    pub add: &'static str,
    pub search: &'static str,
    pub when_launched: &'static str,
    pub open_normally: &'static str,
    pub launch_failed: &'static str,
    pub save_failed: &'static str,
}

const ENGLISH: Texts = Texts {
    title: "Game Carousel",
    choose: "choose",
    enter: "Enter",
    launch: "launch",
    preferences: "Preferences",
    escape: "Esc",
    close: "close",
    nothing_shown: "Nothing to show yet: press P to choose your launchers.",
    launchers: "Launchers",
    other_games: "Other games and gaming apps",
    added: "Added applications",
    add: "Add an application…",
    search: "Search installed applications",
    when_launched: "When launched",
    open_normally: "Open normally",
    launch_failed: "Could not launch",
    save_failed: "Could not save your choice",
};

const FRENCH: Texts = Texts {
    title: "Game Carousel",
    choose: "choisir",
    enter: "Entrée",
    launch: "lancer",
    preferences: "Paramètres",
    escape: "Échap",
    close: "fermer",
    nothing_shown: "Rien à afficher pour l’instant : appuyez sur P pour choisir vos lanceurs.",
    launchers: "Lanceurs",
    other_games: "Autres jeux et applications de jeu",
    added: "Applications ajoutées",
    add: "Ajouter une application…",
    search: "Rechercher parmi les applications installées",
    when_launched: "Au lancement",
    open_normally: "Ouverture normale",
    launch_failed: "Lancement impossible",
    save_failed: "Impossible d’enregistrer ce choix",
};

fn pick<'a>(languages: impl IntoIterator<Item = &'a str>) -> Texts {
    for language in languages {
        match language.split(['_', '.', '@']).next() {
            Some("fr") => return FRENCH,
            Some("en" | "C") => return ENGLISH,
            _ => (),
        }
    }
    ENGLISH
}

/// The texts to display.
pub static T: LazyLock<Texts> = LazyLock::new(|| {
    let languages = glib::language_names();
    pick(languages.iter().map(|language| language.as_str()))
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_known_language_wins() {
        assert_eq!(pick(["fr_FR.UTF-8", "fr", "C"]).close, "fermer");
        assert_eq!(pick(["de_DE", "de", "fr", "C"]).close, "fermer");
        assert_eq!(pick(["en_GB", "fr"]).close, "close");
        assert_eq!(pick(["de_DE", "C"]).close, "close");
    }
}
