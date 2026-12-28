//! Texts in the user's language, English by default. To add a language, add a `Texts`, and its code in `pick`.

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
    pub all_hidden: &'static str,
    pub none_found: &'static str,
    pub shown: &'static str,
    pub shown_help: &'static str,
    pub hidden: &'static str,
    pub hidden_help: &'static str,
    pub add: &'static str,
    pub search: &'static str,
    pub when_launched: &'static str,
    pub open_normally: &'static str,
    pub appearance: &'static str,
    pub style: &'static str,
    pub cards: &'static str,
    pub icons: &'static str,
    pub blur: &'static str,
    pub blur_help: &'static str,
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
    all_hidden: "Everything is hidden: press P to choose what to show.",
    none_found: "No launcher found (Steam, Heroic, Lutris…): press P to add an application.",
    shown: "In the carousel",
    shown_help: "To sort, drag a row or press Alt + ↑ ↓",
    hidden: "Hidden",
    hidden_help: "Steam games come by themselves. Those of other launchers do once they have a shortcut in the applications menu.",
    add: "Add an application…",
    search: "Search installed applications",
    when_launched: "When launched",
    open_normally: "Open normally",
    appearance: "Appearance",
    style: "Style",
    cards: "Cards",
    icons: "Icons",
    blur: "Blur the background",
    blur_help: "If the desktop can do it",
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
    all_hidden: "Tout est masqué : appuyez sur P pour choisir quoi afficher.",
    none_found: "Aucun lanceur trouvé (Steam, Heroic, Lutris…) : appuyez sur P pour ajouter une application.",
    shown: "Dans le carrousel",
    shown_help: "Pour changer l’ordre, glissez une ligne ou appuyez sur Alt + ↑ ↓",
    hidden: "Masqués",
    hidden_help: "Les jeux Steam arrivent tout seuls. Ceux des autres lanceurs, dès qu’ils ont un raccourci dans le menu des applications.",
    add: "Ajouter une application…",
    search: "Rechercher parmi les applications installées",
    when_launched: "Au lancement",
    open_normally: "Ouverture normale",
    appearance: "Apparence",
    style: "Style",
    cards: "Cartes",
    icons: "Icônes",
    blur: "Flouter l’arrière-plan",
    blur_help: "Si le bureau en est capable",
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
