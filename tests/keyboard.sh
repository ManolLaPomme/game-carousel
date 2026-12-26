#!/usr/bin/env bash
# Drives the real program with the keyboard on a virtual screen, with fake launchers.
# Usage: tests/keyboard.sh [path to game-carousel] [folder for screenshots]
# Needs: xvfb-run, dbus-run-session, openbox, xdotool, and ImageMagick's import for screenshots.
set -u
# NixOS always looks for applications there, whatever XDG_DATA_DIRS says: hide it (needs bwrap).
REAL_APPS=$(readlink -f /run/current-system/sw/share/applications)
if [ -n "$(ls "$REAL_APPS" 2>/dev/null)" ]; then
  exec bwrap --dev-bind / / --tmpfs "$REAL_APPS" -- "$BASH" "$0" "$@"
fi
if [ -z "${IN_XVFB-}" ]; then
  exec env IN_XVFB=1 dbus-run-session xvfb-run -a -s "-screen 0 2560x1440x24" "$BASH" "$0" "$@"
fi
PROGRAM=$(realpath "${1:-target/release/game-carousel}")
SHOTS=${2-}
WORK=$(mktemp -d); trap 'kill $(jobs -p) 2>/dev/null; rm -rf "$WORK"' EXIT
# Only the fake applications: never start the real ones.
export HOME=$WORK XDG_DATA_DIRS=$WORK/none XDG_CONFIG_HOME=$WORK/config XDG_DATA_HOME=$WORK/data LANGUAGE=en LC_ALL=C.UTF-8
export GDK_BACKEND=x11 GSK_RENDERER=cairo; unset WAYLAND_DISPLAY
CONFIG=$XDG_CONFIG_HOME/game-carousel/config.ini
APPS=$XDG_DATA_HOME/applications; mkdir -p "$APPS"
[ -n "${ICONS-}" ] && ln -s "$ICONS" "$XDG_DATA_HOME/icons"
printf '#!/bin/sh\necho "$*" >> "%s/launched"\n' "$WORK" > "$WORK/fake"; chmod +x "$WORK/fake"

app() { # id, name, categories, icon, [action]
  printf '[Desktop Entry]\nType=Application\nName=%s\nExec=%s %s\nCategories=%s\nIcon=%s\n' "$2" "$WORK/fake" "$1" "$3" "$4" > "$APPS/$1.desktop"
  [ -n "${5-}" ] && printf 'Actions=%s;\n[Desktop Action %s]\nName=%s\nExec=%s %s:%s\n' "$5" "$5" "$5" "$WORK/fake" "$1" "$5" >> "$APPS/$1.desktop"
}
app steam Steam 'Game;' steam BigPicture
app com.heroicgameslauncher.hgl 'Heroic Games Launcher' 'Game;' com.heroicgameslauncher.hgl
app org.prismlauncher.PrismLauncher 'Prism Launcher' 'Game;' org.prismlauncher.PrismLauncher
app net.lutris.Lutris Lutris 'Game;' net.lutris.Lutris
app somegame 'Some Game' 'Game;' applications-games
app zzeditor 'Zz Editor' 'Utility;' text-editor

FAILED=0
check() { # what, expected, actual
  if [ "$2" = "$3" ]; then echo "ok      $1"; else echo "FAILED  $1: expected '$2', got '$3'"; FAILED=1; fi
}
is_open() { xdotool search --onlyvisible --name '^Game Carousel$' >/dev/null 2>&1 && echo open || echo closed; }
start() {
  "$PROGRAM" 2>>"$WORK/log" &
  for _ in $(seq 100); do [ "$(is_open)" = open ] && break; sleep 0.1; done
  sleep 0.7
}
key() { xdotool key --delay 60 "$@"; sleep 1.2; }
last() { tail -n 1 "$WORK/launched" 2>/dev/null; }
shot() { [ -n "$SHOTS" ] && import -window root "$SHOTS/$1.png"; return 0; }
[ -n "$SHOTS" ] && { mkdir -p "$SHOTS"; SHOTS=$(realpath "$SHOTS"); }

openbox 2>/dev/null & sleep 1
[ -n "${BACKGROUND-}" ] && { picom --backend xrender >/dev/null 2>&1 & sleep 0.5; feh --bg-fill "$BACKGROUND"; }

start; check 'opens' open "$(is_open)"; shot 1-carousel
key Escape; check 'Escape closes' closed "$(is_open)"
start; "$PROGRAM" 2>>"$WORK/log"; sleep 1; check 'starting again closes' closed "$(is_open)"
start; key Return; check 'Enter launches the first one' steam "$(last)"; check 'and closes' closed "$(is_open)"
start; key Right Right Return; check 'two fast presses count twice' org.prismlauncher.PrismLauncher "$(last)"
start; key Left Return; check 'left goes round the loop' net.lutris.Lutris "$(last)"

start; key p; shot 2-preferences; key space; check 'Space hides Steam' visible=false "$(grep -A1 '^\[steam.desktop\]' "$CONFIG" | tail -n 1)"
key Escape; check 'Escape goes back to the carousel' open "$(is_open)"
key Return; check 'Steam is gone' com.heroicgameslauncher.hgl "$(last)"
start; key p; key space; key Down Down Down Down space; key Escape; key Escape; start; key Left Return
check 'a game can be shown' somegame "$(last)"

# Rows of the preferences, one Down apart: 4 launchers, 1 game, "add"…
start; key p; key Down Down Down Down Down; key Return; shot 3-add
xdotool type --delay 60 'zz ed'; sleep 1; shot 4-search; key Return; shot 5-added; key Escape; key Escape; start; key Left Return
check 'any application can be added' zzeditor "$(last)"
# … and now 1 added application before "add", then how to launch Steam.
start; key p; key Down Down Down Down Down Down Down; key Return; key Down Return; shot 6-when-launched; key Escape; key Return
check 'Steam starts in Big Picture' steam:BigPicture "$(last)"

rm -rf "$XDG_CONFIG_HOME"; mkdir -p "$(dirname "$CONFIG")"
for id in steam com.heroicgameslauncher.hgl org.prismlauncher.PrismLauncher net.lutris.Lutris; do printf '[%s.desktop]\nvisible=false\n' $id; done > "$CONFIG"
start; shot 7-empty; key Return; check 'nothing to show: Enter does nothing' open "$(is_open)"; key Escape
printf '[steam.desktop]\naction=Gone\n' > "$CONFIG"; start; key Return; check 'an action that no longer exists opens normally' steam "$(last)"
start; xdotool mousemove 60 300 click 1; sleep 1; check 'a click aside closes' closed "$(is_open)"
grep -v -E 'portal|MESA|DRI3|frame_timings|^$' "$WORK/log" | sort | uniq -c
exit $FAILED
