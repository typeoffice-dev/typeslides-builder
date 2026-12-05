#!/bin/bash
# Usage: ./run.sh <work-dir> [mixed|fit|sweep]. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Exports deck.tsx with `typeslides export`
# ($SG, else typeslides on PATH; TYPECORE_FONTS set) beside copies of the feature deck's theme.ts and
# masters/, writes one copy a face (faces.py), has PowerPoint save a copy of each under the
# PowerPoint lock (laying every diagram out again), writes the text-box copies of the bodies it
# saved (copies.py), has PowerPoint draw the saved decks and the copies as PDF through
# testing/reference render (which takes the lock itself; $REFERENCE names a built binary), and
# reads them into readings.json. With `mixed` it exports mixed.tsx instead, writes one copy a face
# pair (pairs.py) and reads them into mixed-readings.json; with `fit`, fit.tsx, its pairs and
# fit-readings.json; with `sweep`, sweep.tsx, its pairs and sweep-readings.json.
set -eu
dir="$1"
mode="${2:-faces}"
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
repo="$(cd "$here/../../.." && pwd)"
deck="$repo/testing/feature-deck/deck"
cli="${TYPESLIDES_CLI:-typeslides}"
job="$(basename "$dir")"
mkdir -p "$dir/stage" "$dir/saved"
writer_args=()
if [ "$mode" = mixed ]; then
  cp "$here/mixed.tsx" "$dir/stage/deck.tsx"
  writer="$here/pairs.py"
  readings="$here/mixed-readings.json"
elif [ "$mode" = sweep ]; then
  cp "$here/sweep.tsx" "$dir/stage/deck.tsx"
  writer="$here/pairs.py"
  writer_args=(sweep)
  readings="$here/sweep-readings.json"
elif [ "$mode" = fit ]; then
  cp "$here/fit.tsx" "$dir/stage/deck.tsx"
  writer="$here/pairs.py"
  writer_args=(fit)
  readings="$here/fit-readings.json"
else
  cp "$here/deck.tsx" "$dir/stage/deck.tsx"
  writer="$here/faces.py"
  readings="$here/readings.json"
fi
cp "$deck/theme.ts" "$dir/stage/"
cp -R "$deck/masters" "$dir/stage/masters"
# The feature deck's theme and masters hold numbers in EMU, which the imported profile reads.
mkdir -p "$dir/stage/.typeslides"
printf '{ "profiles": { "imported": ["**"] } }\n' > "$dir/stage/.typeslides/config.json"
"$cli" export "$dir/stage" "$dir/exported.pptx"
faces="$(python3 -I "$writer" "$dir/exported.pptx" "$dir/faces" ${writer_args[@]+"${writer_args[@]}"})"
for face in $faces; do
  typeslides_ppt_locked /bin/bash -c '
    . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
    typeslides_ppt_lock
    typeslides_ppt_launch
    typeslides_ppt_refuse_if_blocked "$(basename "$2")" "$(basename "$3")" || exit 3
    typeslides_ppt_watch "$(basename "$2")" "$(basename "$3")"
    out=$(mktemp)
    TYPESLIDES_PPT_PENDING_OUTPUT="$3" typeslides_ppt_osascript 120 "$out" "$1" "$2" "$3" "$4"
    status=$?
    cat "$out"
    rm -f -- "$out"
    exit $status
  ' _ "$here/../diagram-cache/save_copy.applescript" \
    "$dir/faces/$face.pptx" "$dir/saved/$face.pptx" "$job"
done
# shellcheck disable=SC2086
python3 -I "$here/copies.py" "$dir/saved" "$dir/saved" $faces
if [ -n "${REFERENCE:-}" ]; then reference=("$REFERENCE"); else
  reference=(cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" --); fi
"${reference[@]}" render "$dir"/saved/*.pptx --out "$dir/out" --repo-root "$dir/saved"
python3 -I "$here/read.py" "$dir/saved/nodes.json" "$dir/out" "$readings"
