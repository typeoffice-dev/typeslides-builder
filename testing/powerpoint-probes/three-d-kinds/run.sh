#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the decks, has PowerPoint draw each
# through testing/reference render, which takes the PowerPoint lock itself, one deck a hold, and reads the
# images of the PDFs into readings.json. TYPESLIDES_REFERENCE names a built `reference` to use instead.
set -eu
dir="${1:?a work folder}"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
reference=(cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" --)
[[ -n "${TYPESLIDES_REFERENCE:-}" ]] && reference=("$TYPESLIDES_REFERENCE")
python3 -I "$here/make_decks.py" "$dir"
for deck in "$dir"/*.pptx; do
  name="$(basename "$deck" .pptx)"
  "${reference[@]}" render "$deck" --out "$dir/out" --repo-root "$dir" > /dev/null
  cp "$dir/out/$name/deck.pdf" "$dir/$name.ref.pdf"
done
python3 -I "$here/read.py" "$dir"
