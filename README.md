# Game Carousel

Press a shortcut, pick Steam, Heroic, Prism or any other launcher from a see-through carousel, press Enter.
No mouse needed.

| Key | |
|---|---|
| <kbd>←</kbd> <kbd>→</kbd> | choose |
| <kbd>Enter</kbd> | launch |
| <kbd>P</kbd> | preferences |
| <kbd>Esc</kbd> | close (or start Game Carousel again) |

The mouse works too: wheel to choose, click to launch, click aside to close.

## What it shows

Nothing to set up: installed launchers are found on first start. In the preferences you can

- hide a launcher, or show any other installed game;
- add any other installed application;
- choose what an application opens, among what it offers itself — for Steam: library, Big Picture…

Launchers known today: Steam, Heroic, Prism Launcher, Hyprism, Lutris, Faugus, Bottles, itch and RetroArch.
A game appears as soon as it has a shortcut in your applications menu; Game Carousel does not read
the libraries of the launchers.

Choices are kept in `~/.config/game-carousel/config.ini`. The interface is in English and French.

## Install

Game Carousel is developed on GNOME (Wayland), with GTK 4.12 and libadwaita 1.6 or later.

**Nix**

```sh
nix profile install .
```

**From source**: install Rust, and the development files of GTK 4 and libadwaita, then

```sh
cargo build --release
install -Dm755 target/release/game-carousel ~/.local/bin/game-carousel
install -Dm644 -t ~/.local/share/applications data/*.desktop
install -Dm644 -t ~/.local/share/icons/hicolor/scalable/apps data/*.svg
```

**Then give it a shortcut**: an application cannot choose its own. In GNOME, open Settings, the keyboard
shortcuts, and add a custom one that runs `game-carousel`, for instance on <kbd>Super</kbd>+<kbd>G</kbd>.

## Develop

`nix develop` opens a shell with everything needed.

```sh
cargo test              # geometry, settings, languages, known launchers
cargo clippy --all-targets
tests/keyboard.sh       # the real program, driven by the keyboard on a virtual screen, with fake launchers
```

- **Add a launcher**: one line in `src/launchers.rs`, with the names of its desktop files.
- **Add a language**: one block in `src/i18n.rs`.
- **Package it with a wrapper** that changes the environment: set `GAME_CAROUSEL_RESTORE_<VARIABLE>` to the
  original value, and launched programs get it back (see `package.nix`).

## License

MIT
