#!/bin/bash
# runs the island on a screen of its own and uses it like a person would
# needs: xvfb xauth openbox picom xdotool xclip imagemagick dbus-x11 python3-dbus python3-gi libnotify-bin hsetroot xterm
set -euo pipefail
program=$(realpath "$1")
shots=$(realpath -m "${2:-shots}")
here=$(realpath "$(dirname "$0")")
mkdir -p "$shots"

if [ -z "${INSIDE:-}" ]; then
    export INSIDE=1 XDG_RUNTIME_DIR XDG_CONFIG_HOME
    XDG_RUNTIME_DIR=$(mktemp -d)
    XDG_CONFIG_HOME=$(mktemp -d)
    exec xvfb-run -a -s "-screen 0 1280x720x24 +extension Composite" \
        dbus-run-session -- "$0" "$program" "$shots"
fi

fail() {
    shot failed
    echo "FAILED: $1"
    exit 1
}
shot() { import -window root "$shots/$1.png"; }
# the colour of one place on the screen, from 0 to 255
light() {
    import -window root -crop "${3:-1}x${4:-1}+$1+$2" +repage miff:- |
        convert - -scale 1x1! -depth 8 -format '%[fx:int(255*(r+g+b)/3)]' info:
}

started=()
trap 'kill "${started[@]}" 2>/dev/null || true' EXIT
openbox & started+=($!)
picom --backend xrender --config /dev/null & started+=($!)
convert -size 1280x720 gradient:'#7fa8d8'-'#e8d8c0' "$shots/wall.png"
hsetroot -fill "$shots/wall.png"
rm -f "$shots/wall.png"
xdotool mousemove 200 600
sleep 1

python3 "$here/player.py" & player=$!
started+=("$player")
sleep 1
kill -STOP "$player"

"$program" & island=$!
started+=("$island")
sleep 3
kill -0 "$island" || fail "it stopped"
shot clock
# average a small strip inside the top of the pill so a falling snowflake cannot trip it
[ "$(light 632 14 16 6)" -lt 90 ] || fail "no dark pill at the top"
[ "$(light 300 20)" -gt 90 ] || fail "something covers the screen next to it"

# only one at a time
timeout 5 "$program" || fail "a second one did not leave by itself"

xdotool mousemove 640 22
sleep 1
xdotool click 1
sleep 1.5
shot home
[ "$(light 640 180)" -lt 90 ] || fail "it did not open"
xdotool mousemove 200 600
sleep 2
shot closed
[ "$(light 640 180)" -gt 90 ] || fail "it did not close"

kill -CONT "$player"
sleep 3
shot music
xdotool mousemove 640 22
sleep 1
xdotool click 1
sleep 1.5
shot player
xdotool mousemove 200 600
sleep 1.5

notify-send -a Chat Sam 'Are we <b>still</b> on for tonight?'
sleep 1.2
shot message
sleep 6

printf 'copied on linux' | xclip -selection clipboard
sleep 1
printf 'something else' | xclip -selection clipboard
sleep 1
xdotool mousemove 640 22
sleep 1
xdotool click 1
sleep 1.5
# the last tab, then the second text in the list
xdotool mousemove 733 30 click 1
sleep 1.5
shot clipboard
xdotool mousemove 600 121 click 1
sleep 1
[ "$(timeout 5 xclip -o -selection clipboard)" = 'copied on linux' ] || fail "it did not copy the text again"
xdotool mousemove 200 600
sleep 2

xterm -bg white -fullscreen & film=$!
sleep 3
shot full-screen
[ "$(light 632 14 16 6)" -gt 200 ] || fail "it stays in front of a full screen window"
kill "$film"
sleep 3
[ "$(light 632 14 16 6)" -lt 90 ] || fail "it did not come back"

# games get a small bar with numbers
xterm -name somegame -bg white -fullscreen & game=$!
sleep 3
shot game
[ "$(light 602 25)" -lt 90 ] || fail "no numbers in a game"
kill "$game"
sleep 3

xdotool mousemove 640 22
sleep 0.5
xdotool click 3
sleep 0.8
shot menu
# the last row says quit
xdotool mousemove_relative 0 62
sleep 0.4
shot menu-quit
xdotool click 1
for _ in $(seq 40); do
    kill -0 "$island" 2>/dev/null || break
    sleep 0.1
done
kill -0 "$island" 2>/dev/null && fail "it did not quit"
wait "$island" || fail "it crashed"
echo "all fine"
