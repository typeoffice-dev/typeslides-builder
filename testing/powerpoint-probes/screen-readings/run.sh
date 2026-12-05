#!/bin/bash
# Usage: ./run.sh <shot-dir> [--dry] [reading numbers...]
# Writes the decks into the job folder and drives them on screen under the PowerPoint lock, held
# for the whole burst. Without --dry it brings PowerPoint to the front and posts clicks and keys,
# so it runs only with the person's consent for the foreground. Prints one JSON line per reading.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
job="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/screen-read"
mkdir -p "$job" "$1"
python3 -I "$here/make_decks.py" "$job" || exit 1
# drive.py takes the PowerPoint lock itself (../lib/powerpoint.py).
exec python3 -I "$here/drive.py" "$job" "$@"
