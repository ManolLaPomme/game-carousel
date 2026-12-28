#!/usr/bin/env bash
# Drives the real program with the keyboard on a virtual screen, with fake launchers.
# Usage: [DESKTOP=x11|sway|hyprland] tests/keyboard.sh [path to game-carousel] [folder for screenshots]
# Needs dbus-run-session, and
# - x11 (default, a maximized window): xvfb-run, openbox, xdotool, and ImageMagick's import for screenshots;
# - sway, hyprland (a layer over the screen): the compositor (and labwc and wlr-randr around Hyprland), wtype, and grim for screenshots.
set -u
# NixOS always looks for applications there, whatever XDG_DATA_DIRS says: hide it (needs bwrap).
REAL_APPS=$(readlink -f /run/current-system/sw/share/applications)
if [ -n "$(ls "$REAL_APPS" 2>/dev/null)" ]; then
  exec bwrap --dev-bind / / --tmpfs "$REAL_APPS" -- "$BASH" "$0" "$@"
fi
DESKTOP=${DESKTOP-x11}
case $DESKTOP in x11|sway|hyprland) ;; *) echo "DESKTOP: x11, sway or hyprland" >&2; exit 2 ;; esac
if [ -z "${INSIDE-}" ]; then
  screen=(); [ "$DESKTOP" = x11 ] && screen=(xvfb-run -a -s '-screen 0 2560x1440x24')
  exec env INSIDE=1 dbus-run-session "${screen[@]}" "$BASH" "$0" "$@"
fi
PROGRAM=$(realpath "${1:-target/release/game-carousel}")
SHOTS=${2-}
# A short path: sockets go there.
WORK=$(mktemp -d /tmp/XXXXXX) || exit 1; trap 'kill $(jobs -p) 2>/dev/null; rm -rf "$WORK"' EXIT
# Only the fake applications: never start the real ones.
export HOME=$WORK XDG_DATA_DIRS=$WORK/none XDG_CONFIG_HOME=$WORK/config XDG_DATA_HOME=$WORK/data LANGUAGE=en LC_ALL=C.UTF-8
export GSK_RENDERER=cairo; unset WAYLAND_DISPLAY
CONFIG=$XDG_CONFIG_HOME/game-carousel/config.ini
APPS=$XDG_DATA_HOME/applications; mkdir -p "$APPS"
[ -n "${ICONS-}" ] && ln -s "$ICONS" "$XDG_DATA_HOME/icons"
printf '#!/bin/sh\necho "$*" >> "%s/launched"\n' "$WORK" > "$WORK/fake"; chmod +x "$WORK/fake"

app() { # id, name, categories, icon, [action]
  printf '[Desktop Entry]\nType=Application\nName=%s\nExec=%s %s\nCategories=%s\nIcon=%s\n' "$2" "$WORK/fake" "$1" "$3" "$4" > "$APPS/$1.desktop"
  [ -n "${5-}" ] && printf 'Actions=%s;\n[Desktop Action %s]\nName=%s\nExec=%s %s:%s\n' "$5" "$5" "$5" "$WORK/fake" "$1" "$5" >> "$APPS/$1.desktop"
}
app steam Steam 'Game;' steam BigPicture; sed -i '0,/^Exec=.*/s//& %U/' "$APPS/steam.desktop"
app com.heroicgameslauncher.hgl 'Heroic Games Launcher' 'Game;' com.heroicgameslauncher.hgl
app org.prismlauncher.PrismLauncher 'Prism Launcher' 'Game;' org.prismlauncher.PrismLauncher
app net.lutris.Lutris Lutris 'Game;' net.lutris.Lutris
app somegame 'Some Game' 'Game;' applications-games
STEAM=$XDG_DATA_HOME/Steam; mkdir -p "$STEAM/steamapps" "$STEAM/appcache/librarycache/10"
printf '"AppState"\n{\n\t"appid"\t\t"10"\n\t"name"\t\t"Cover Game"\n\t"StateFlags"\t\t"4"\n}\n' > "$STEAM/steamapps/appmanifest_10.acf"
[ -n "${COVER-}" ] && cp "$COVER" "$STEAM/appcache/librarycache/10/library_600x900.jpg" || touch "$STEAM/appcache/librarycache/10/library_600x900.jpg"
app zzeditor 'Zz Editor' 'Utility;' text-editor

FAILED=0
check() { # what, expected, actual
  if [ "$2" = "$3" ]; then echo "ok      $1"; else echo "FAILED  $1: expected '$2', got '$3'"; FAILED=1; fi
}
start() {
  cat "$WORK/now" >> "$WORK/log" 2>/dev/null
  WAYLAND_DEBUG=client "$PROGRAM" 2>"$WORK/now" & PID=$!
  for _ in $(seq 100); do [ "$(is_open)" = open ] && break; sleep 0.1; done
  sleep 0.7
}
last() { tail -n 1 "$WORK/launched" 2>/dev/null; }
shot() { [ -n "$SHOTS" ] && capture "$SHOTS/$1.png"; return 0; }
[ -n "$SHOTS" ] && { mkdir -p "$SHOTS"; SHOTS=$(realpath "$SHOTS"); }

# What depends on the desktop: is_open, key, text, capture.
wayland() { # command starting the compositor
  export XDG_RUNTIME_DIR=$WORK/run GDK_BACKEND=wayland; unset DISPLAY; mkdir -p -m 700 "$XDG_RUNTIME_DIR"
  local known; known=$(ls "$XDG_RUNTIME_DIR")
  "$@" >"$WORK/compositor" 2>&1 &
  for _ in $(seq 100); do
    new=$(ls "$XDG_RUNTIME_DIR" | grep -x 'wayland-.' | grep -vxF "$known") && break; sleep 0.1
  done
  [ -n "$new" ] || { cat "$WORK/compositor"; exit 1; }
  export WAYLAND_DISPLAY=$new; sleep 2
  [ -n "${BACKGROUND-}" ] && { swaybg -m fill -i "$BACKGROUND" >/dev/null 2>&1 & sleep 1; }
  # Open means: running, with a layer as large as the screen, bars included.
  is_open() {
    local screen; screen=$(sed -n 's/.*wl_output.*\.mode([0-9]*, \([0-9]*, [0-9]*\),.*/\1/p' "$WORK/now" | tail -n 1)
    kill -0 "$PID" 2>/dev/null && grep -q "layer_surface_v1.*\.configure([0-9]*, ${screen:-unknown})" "$WORK/now" && echo open || echo closed
  }
  # The pause leaves the program the time to notice this new keyboard.
  key() { local keys=(-s 300); for k in "$@"; do
      case $k in alt+*) keys+=(-M alt -k "${k#alt+}" -m alt -s 60) ;; *) keys+=(-k "$k" -s 60) ;; esac
    done; wtype "${keys[@]}"; sleep 1.2; }
  text() { wtype -s 300 -d 60 "$1"; }
  capture() { grim "$1"; }
}
case $DESKTOP in
  x11)
    export GDK_BACKEND=x11
    XDG_DATA_DIRS=/usr/local/share:/usr/share openbox 2>/dev/null & sleep 1 # it needs its themes
    [ -n "${BACKGROUND-}" ] && { picom --backend xrender >/dev/null 2>&1 & sleep 0.5; feh --bg-fill "$BACKGROUND"; }
    # Open means: a window as large as the screen.
    is_open() { xdotool search --onlyvisible --name '^Game Carousel$' getwindowgeometry 2>/dev/null | grep -q 'Geometry: 2560x1440' && echo open || echo closed; }
    key() { xdotool key --delay 60 "$@"; sleep 1.2; }
    text() { xdotool type --delay 60 "$1"; }
    capture() { import -window root "$1"; } ;;
  sway|hyprland)
    printf 'output * resolution 2560x1440\nbar {\n position top\n}\n' > "$WORK/sway"
    echo 'hl.monitor({ output = "", mode = "2560x1440", position = "0x0", scale = 1 })' > "$WORK/hyprland.lua"
    # Never the real screen: no seat, and Hyprland, which cannot do without a screen, inside labwc.
    export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 LIBSEAT_BACKEND=none
    if [ "$DESKTOP" = sway ]; then
      WLR_RENDERER=pixman wayland sway -c "$WORK/sway"
    else
      wayland labwc
      wlr-randr --output HEADLESS-1 --custom-mode 2560x1440
      wayland Hyprland -c "$WORK/hyprland.lua"
    fi ;;
esac

start; check 'opens' open "$(is_open)"; shot 1-carousel
key Escape; check 'Escape closes' closed "$(is_open)"
start; "$PROGRAM" 2>>"$WORK/log"; sleep 1; check 'starting again closes' closed "$(is_open)"
start; key Return; check 'Enter launches the first one' steam "$(last)"; check 'and closes' closed "$(is_open)"
start; key Right Right Return; check 'two fast presses count twice' org.prismlauncher.PrismLauncher "$(last)"
start; key Return; check 'opens on the last one launched' org.prismlauncher.PrismLauncher "$(last)"
start; key Right Right Return; check 'the first one comes after the last one' steam "$(last)"
start; key Left Return; check 'and the last one before the first one' net.lutris.Lutris "$(last)"

rm -rf "$XDG_CONFIG_HOME"
# Rows of the preferences, one Down apart: those shown, those hidden, "add", how to launch each.
start; key p; shot 2-preferences; key space; check 'Space hides Steam' visible=false "$(grep -A1 '^\[steam.desktop\]' "$CONFIG" | tail -n 1)"
key Escape; check 'Escape goes back to the carousel' open "$(is_open)"
key Return; check 'Steam is gone' com.heroicgameslauncher.hgl "$(last)"
# Heroic, Prism, Lutris / Steam, Cover Game, Some Game
start; key p; key Down Down Down Down Down space; key Escape; key Left Return; check 'a game can be shown' somegame "$(last)"
# Heroic, Prism, Lutris, Some Game / Steam, Cover Game
start; key p; key Down Down Down Down Down space; key Escape; key Right Return
check 'a Steam game can be shown without any shortcut' 'steam -silent -applaunch 10' "$(last)"
# Heroic, Prism, Lutris, Some Game, Cover Game / Steam
start; key p; key alt+Down alt+Down; shot 3-sorted
check 'Alt + Down moves a row, and again' 'order=org.prismlauncher.PrismLauncher.desktop;net.lutris.Lutris.desktop;com.heroicgameslauncher.hgl.desktop;somegame.desktop;steam-10;' "$(grep ^order= "$CONFIG")"
key Escape; key Right Return; check 'the carousel follows this order' org.prismlauncher.PrismLauncher "$(last)"
start; key p; key Down Down Down Down Down Down Return; shot 4-add
text 'zz ed'; sleep 1; shot 5-search; key Return; shot 6-added; key Escape; key Left Return
check 'any application can be added' zzeditor "$(last)"
# Prism, Lutris, Heroic, Some Game, Cover Game, Zz Editor / Steam
start; key p; key Down Down Down Down Down Down space; key Down Down Return; key Down Return; shot 7-when-launched
key Down Return; key Down Return; check 'icons can replace the cards' style=icons "$(grep ^style= "$CONFIG")"
key Down space; check 'the background can be blurred' blur=true "$(grep ^blur= "$CONFIG")"; shot 8-blurred; key Escape; key Right Return
check 'Steam starts in Big Picture' steam:BigPicture "$(last)"

rm -rf "$XDG_CONFIG_HOME"; mkdir -p "$(dirname "$CONFIG")"
for id in steam com.heroicgameslauncher.hgl org.prismlauncher.PrismLauncher net.lutris.Lutris; do printf '[%s.desktop]\nvisible=false\n' $id; done > "$CONFIG"
start; shot 9-empty; key Return; check 'nothing to show: Enter does nothing' open "$(is_open)"; key Escape
printf '[steam.desktop]\naction=Gone\n' > "$CONFIG"; start; key Return; check 'an action that no longer exists opens normally' steam "$(last)"
# No simulated mouse stays long enough under Wayland to try this one there.
if [ "$DESKTOP" = x11 ]; then
  start; xdotool mousemove 60 300 click 1; sleep 1; check 'a click aside closes' closed "$(is_open)"
fi
cat "$WORK/now" >> "$WORK/log"; grep -v -E '^\[ *[0-9]+[.:]|portal|MESA|DRI3|frame_timings|^$' "$WORK/log" | sort | uniq -c
exit $FAILED
