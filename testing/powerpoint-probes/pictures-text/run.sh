#!/bin/bash
# Usage: ./run.sh <work-dir> [<deck>...]. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the decks, places the files
# the `links` deck links beside the job folders (typeslides-powerpoint/s4-links), has PowerPoint draw the
# decks through testing/reference render (which takes the PowerPoint lock itself, one deck per
# hold; do not wrap this in lockf) and reads the result into readings.json. `$REFERENCE` names a
# built reference binary to use instead of `cargo run`. Named decks alone are drawn.
set -u
dir="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
links="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/s4-links"
mkdir -p "$dir/decks" "$links"
python3 -I "$here/make_decks.py" "$dir/decks" "$links" || exit 1
decks=()
if [ $# -eq 0 ]; then
  decks=("$dir"/decks/*.pptx)
else
  for name in "$@"; do decks+=("$dir/decks/$name.pptx"); done
fi
start=$(date +%s)
for deck in "${decks[@]}"; do
  if [ -n "${REFERENCE:-}" ]; then
    "$REFERENCE" render "$deck" --out "$dir/out" --repo-root "$dir/decks" || echo "failed: $deck"
  else
    cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "$deck" \
      --out "$dir/out" --repo-root "$dir/decks" || echo "failed: $deck"
  fi
done
echo "pictures-text: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir/decks" "$dir/out" "$here/readings.json"
