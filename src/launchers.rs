//! Launchers shown without any setup, in carousel order until the user chooses another.
//!
//! Each launcher lists every desktop file ID it is known to be installed under (distribution
//! package, Flatpak…). To support another launcher, add a line.

/// Distribution package, Flatpak, Snap.
pub const STEAM: &[&str] = &["steam.desktop", "com.valvesoftware.Steam.desktop", "steam_steam.desktop"];

const KNOWN: &[&[&str]] = &[
    STEAM,
    &["com.heroicgameslauncher.hgl.desktop", "heroic.desktop"],
    &["org.prismlauncher.PrismLauncher.desktop"],
    &["io.github.hyprismteam.Hyprism.desktop"],
    &["net.lutris.Lutris.desktop"],
    &["io.github.Faugus.faugus-launcher.desktop"],
    &["com.usebottles.bottles.desktop"],
    &["io.itch.itch.desktop", "itch.desktop"],
    &["org.libretro.RetroArch.desktop", "com.libretro.RetroArch.desktop", "retroarch.desktop"],
];

/// Place of a known launcher in the carousel, or `None` if it is not one.
pub fn rank(id: &str) -> Option<usize> {
    KNOWN.iter().position(|ids| ids.contains(&id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_is_a_desktop_file_listed_once() {
        let mut ids: Vec<_> = KNOWN.iter().flat_map(|ids| ids.iter()).collect();
        assert!(ids.iter().all(|id| id.ends_with(".desktop")));
        let total = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), total);
    }

    #[test]
    fn the_same_launcher_has_one_rank_whatever_its_package() {
        assert_eq!(rank("steam.desktop"), rank("com.valvesoftware.Steam.desktop"));
        assert_eq!(rank("unknown.desktop"), None);
    }
}
