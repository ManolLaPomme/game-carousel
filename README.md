# Game Carousel

Press a shortcut, pick Steam, Heroic, Prism, any other launcher or a game from a see-through carousel, press Enter.
No mouse needed.

![The carousel, on top of the desktop](docs/carousel.webp)

<sub>The pictures of the games belong to their publishers: they are not covered by the license of this project.</sub>

| Key | |
|---|---|
| <kbd>←</kbd> <kbd>→</kbd> | choose |
| <kbd>Enter</kbd> | launch |
| <kbd>P</kbd> | preferences |
| <kbd>Esc</kbd> | close (or start Game Carousel again) |

The mouse works too: wheel to choose, click to launch, click aside to close.

## What it shows

Nothing to set up: installed launchers are found on first start. The carousel then opens on the last thing you launched.
In the preferences you can

- show or hide launchers and games;
- sort them: drag a row, or press <kbd>Alt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd>;
- add any other installed application;
- go back to a plain row of icons (*Style*), as below;
- choose what an application opens, among what it offers itself — for Steam: library, Big Picture…;
- blur the background, where the desktop can do it: GNOME 51, Hyprland, Niri, KDE Plasma, COSMIC, with a recent GTK.

| Preferences | Style: icons |
|---|---|
| ![The preferences](docs/preferences.webp) | ![The carousel as a row of icons](docs/icons.webp) |

Launchers known today: Steam, Heroic, Prism Launcher, Hyprism, Lutris, Faugus, Bottles, itch and RetroArch.

**Games.** Those installed by Steam are found by themselves, with their pictures, once Steam has shown them in its library.
Any other game is listed as soon as it has a shortcut in your applications menu. Many launchers can create one; Prism
Launcher does it for an instance. Otherwise, write a file such as `~/.local/share/applications/my-game.desktop`:

```ini
[Desktop Entry]
Type=Application
Name=My Game
Exec=/path/to/my-game
Icon=/path/to/picture.png
Categories=Game;
```

Such a game, like a launcher, gets a card in the main colour of its icon.

Choices are kept in `~/.config/game-carousel/config.ini`. The interface is in English and French, and follows
the light or dark style and the text size of the system.

## Install

It needs GTK 4.12, libadwaita 1.6 and gtk4-layer-shell, or later, and a D-Bus session as every usual desktop has.

| Desktop | Carousel shown as | |
|---|---|---|
| GNOME | a see-through maximized window | tested |
| Hyprland, Sway | a layer over the whole screen | tested |
| KDE Plasma, COSMIC, Niri, labwc, and others with the *layer shell* protocol | a layer over the whole screen | should work |
| X11 | a maximized window, see-through with a compositor such as picom | not supported, may work |

Nothing to choose: Game Carousel asks the desktop what it can do. Reports about the untested ones are welcome.

**Nix**, with flakes enabled:

```sh
nix profile install github:ManolLaPomme/game-carousel
```

**From source**: install Rust 1.93 or later (from [rustup](https://rustup.rs) if your distribution has an older one) and
the development files of the three libraries:

- Arch: `gtk4 libadwaita gtk4-layer-shell`
- Debian 13: `pkg-config libgtk-4-dev libadwaita-1-dev libgtk4-layer-shell-dev`

Then, with `git`, download the code into a new `game-carousel` folder, build it and install it:

```sh
git clone https://github.com/ManolLaPomme/game-carousel
cd game-carousel
cargo build --release
install -Dm755 target/release/game-carousel ~/.local/bin/game-carousel
install -Dm644 -t ~/.local/share/applications data/*.desktop
install -Dm644 -t ~/.local/share/icons/hicolor/scalable/apps data/*.svg
```

If `~/.local/bin` did not exist before, log out and in again: your session does not know it yet.
To uninstall, remove these files and `~/.config/game-carousel`.

**Then give it a shortcut**: an application cannot choose its own. For instance, on <kbd>Super</kbd>+<kbd>G</kbd>:

- GNOME: in Settings, the keyboard shortcuts, add a custom one that runs `game-carousel`;
- Hyprland, `hyprland.lua`: `hl.bind("SUPER + G", hl.dsp.exec_cmd("game-carousel"))`;
  with an older `hyprland.conf`: `bind = SUPER, G, exec, game-carousel`;
- Sway: `bindsym Mod4+g exec game-carousel`;
- elsewhere: a custom shortcut, in the settings of the desktop, that runs `game-carousel`.

## Develop

`nix develop` opens a shell with everything needed, except Hyprland.

```sh
cargo test              # geometry, colours, settings, languages, known launchers, Steam games
cargo clippy --all-targets
tests/keyboard.sh       # the real program, driven by the keyboard on a virtual screen, with fake launchers
DESKTOP=sway tests/keyboard.sh       # the same in Sway; also: hyprland
```

- **Add a launcher**: one line in `src/launchers.rs`, with the names of its desktop files.
- **Add a language**: in `src/i18n.rs`, one block and its code in `pick`; in `data/*.desktop`, its `Comment` and `Keywords`.
- **Package it with a wrapper** that changes the environment: set `GAME_CAROUSEL_RESTORE_<VARIABLE>` to the
  original value, and launched programs get it back (see `package.nix`).

## License

[MIT](LICENSE)
