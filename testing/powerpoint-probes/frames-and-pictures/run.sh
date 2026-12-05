#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the decks, has PowerPoint
# draw them through testing/reference render (which takes the PowerPoint lock itself, one deck
# per hold; do not wrap this in lockf), has PowerPoint save a copy of the decks whose saved XML
# is read (one deck per lock hold, a save still running after 120 s stopped and its dialog
# cancelled), and reads the result into readings.json. The decks PowerPoint may ask to repair go
# last. REFERENCE names a built `reference` binary to use instead of `cargo run`.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/wait-written.sh"
. "$probes/lib/powerpoint.sh"
mkdir -p "$dir/decks" "$dir/saved"
python3 -I "$here/make_decks.py" "$dir/decks" || exit 1
cp "$repo/testing/consistency/decks/transform-effect.pptx" "$dir/decks/transform-effect.pptx"
reference() {
  if [ -n "${REFERENCE:-}" ]; then
    "$REFERENCE" "$@"
  else
    cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- "$@"
  fi
}
start=$(date +%s)
for deck in blip-xfrm blip-xfrm-stripped svg svg-fonts svg-boxes emf-plus emf-palette frame-unknown-choice \
  frame-locked-canvas frame-locked-canvas-two frame-locked-canvas-scaled \
  frame-unknown-in-known-choice frame-unknown-bare model3d model3d-gltf-binary; do
  reference render "$dir/decks/$deck.pptx" --out "$dir/out" --repo-root "$dir/decks"
done
# PowerPoint does not draw an 8-bit lossless JPEG the same way on two exports, so the JPEG
# deck is exported twice as PDF, without the render's comparison, and its pictures read.
mkdir -p "$dir/out/jpeg"
typeslides_ppt_locked /bin/bash -c '
  if [ -n "${REFERENCE:-}" ]; then
    "$REFERENCE" export "$1/decks/jpeg.pptx" "$1/out/jpeg/a.pdf" "$1/out/jpeg/b.pdf"
  else
    cargo run -q --manifest-path "$2/testing/reference/Cargo.toml" -- export \
      "$1/decks/jpeg.pptx" "$1/out/jpeg/a.pdf" "$1/out/jpeg/b.pdf"
  fi
' _ "$dir" "$repo" || exit 1
wait_written "$dir/out/jpeg/a.pdf" "$dir/out/jpeg/b.pdf" || { echo "jpeg PDFs not written; job folder kept: $dir"; exit 1; }
# The filter decks are read from the 300 dpi rasters their PDFs embed, one export each.
for deck in svg-filters svg-maps svg-blurs; do
  mkdir -p "$dir/out/$deck"
  typeslides_ppt_locked /bin/bash -c '
    if [ -n "${REFERENCE:-}" ]; then
      "$REFERENCE" export "$1/decks/$3.pptx" "$1/out/$3/deck.pdf"
    else
      cargo run -q --manifest-path "$2/testing/reference/Cargo.toml" -- export \
        "$1/decks/$3.pptx" "$1/out/$3/deck.pdf"
    fi
  ' _ "$dir" "$repo" "$deck" || exit 1
  wait_written "$dir/out/$deck/deck.pdf" || { echo "$deck PDF not written; job folder kept: $dir"; exit 1; }
done
for deck in transform-effect blip-xfrm model3d; do
  typeslides_ppt_locked /bin/bash -c '
    here="$1"; dir="$2"; name="$3"
    . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
    typeslides_ppt_lock
    . "$here/../wait-written.sh"
    typeslides_ppt_launch
    typeslides_ppt_refuse_if_blocked "$name.pptx" || exit 3
    typeslides_ppt_watch "$name.pptx"
    TYPESLIDES_PPT_PENDING_OUTPUT="$dir/saved/$name.pptx" typeslides_ppt_osascript 120 "$dir/$name.out" \
      "$here/../smartart-drawing/save_copy.applescript" "$dir/decks/$name.pptx" \
      "$dir/saved/$name.pptx" "$name.pptx" "$name.pptx"
    [ $? -eq 124 ] && echo "TIMEOUT on $name"
    # The open can stop at a dialog and the AppleEvent time out on its own: clear it either way.
    cleared=$(osascript "$here/../cancel-dialog.applescript" "$name.pptx")
    [ "$cleared" = "none" ] || echo "DIALOG on $name: $cleared"
    # An open or save that failed can leave the deck open: the exit path closes it by name.
    typeslides_ppt_close_left || echo "STUCK: a window of $name is still open in PowerPoint"
    wait_written "$dir/saved/$name.pptx" || echo "NO COPY of $name (missing or 0 bytes)"
  ' _ "$here" "$dir" "$deck"
done
echo "frames-and-pictures: $(( $(date +%s) - start )) s in PowerPoint"
version=$(defaults read "/Applications/Microsoft PowerPoint.app/Contents/Info.plist" CFBundleShortVersionString)
build=$(defaults read "/Applications/Microsoft PowerPoint.app/Contents/Info.plist" CFBundleVersion)
python3 -I "$here/read.py" "$dir/decks/manifest.json" "$dir/out" "$dir/saved" "$here/readings.json" \
  "$version ($build)"
