#!/bin/sh
# Records the 100x30 catalog preview, asciiverse/five-hundred.cast (hub/RECORDING.md).
# play-preview.py plays by what the game logs. No sound. Needs asciinema 3.
#   asciiverse/record-preview.sh target/release/five-hundred [out.cast]
set -eu
binary=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
here=$(cd "$(dirname "$0")" && pwd)
out=$(realpath -m "${2:-$here/five-hundred.cast}")
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
mkdir "$home/bin" && cp "$binary" "$home/bin/five-hundred" && cp "$here/play-preview.py" "$home/"
cd "$home"  # nothing in the recording names a local path
HOME="$home" XDG_STATE_HOME="$home/state" PATH="$home/bin:$PATH" USER=player LOGNAME=player \
TERM=xterm-256color COLORTERM=truecolor LANG=C.UTF-8 \
asciinema rec --headless --overwrite -q --window-size 100x30 --idle-time-limit 2 \
  --capture-env "TERM,COLORTERM,LANG" --title "Five Hundred" \
  --command "python3 -I play-preview.py" "$home/raw.cast"
# up to where the program gives the screen back, so that it ends on the game
grep -v '1049l' "$home/raw.cast" > "$out"
