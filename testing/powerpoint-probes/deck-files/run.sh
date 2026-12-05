#!/bin/bash
# Usage: run.sh <readings.json>. Exports testing/decks/deck-files with `typeslides export` (TYPECORE_FONTS
# set, `typeslides` on PATH or in $SG) and writes three packages from it: empty, whose smart tags file is an
# empty SmartTagStore11Container, raw, whose smart tags file is four bytes that are no store, and
# nostore, without the smart tags element, relationship and part, its run still naming smtId 1. Under the
# machine-wide lock $TYPESLIDES_POWERPOINT_LOCK (/tmp/typeoffice-powerpoint.lock by default) it has
# PowerPoint open each package through ../open, save a copy of each that opened through
# ../diagram-cache/save_copy.applescript (by the job folder's name, never the active presentation),
# and open each copy; then read.py writes what every package holds into <readings.json>. The saved
# copies are kept beside it as saved-<case>.pptx.
set -u
out="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
cli="${TYPESLIDES_CLI:-typeslides}"
cases="deck-files deck-files-empty deck-files-raw deck-files-nostore"
stage="$(mktemp -d)"
"$cli" export "$here/../../decks/deck-files" "$stage/deck-files.pptx" || exit 1
python3 -I - "$stage" <<'PY' || exit 1
import re, struct, sys, zipfile
stage = sys.argv[1]
TAGS = "ppt/smartTags/smartTags1.bin"
# cBags 0, then a PropertyBagStore with no factoid types: cFactoidType, cbHdr 0xC, sVer 0x0100,
# cfactoid, cste 0 (MS-PPT 2.11.28, MS-OSHARED 2.3.4.1).
empty = struct.pack("<IIHHII", 0, 0, 0x0C, 0x0100, 0, 0)
for name, data in (("deck-files-empty", empty), ("deck-files-raw", bytes([0x0F, 0x00, 0x06, 0x14]))):
    with zipfile.ZipFile(f"{stage}/deck-files.pptx") as zin, \
            zipfile.ZipFile(f"{stage}/{name}.pptx", "w", zipfile.ZIP_DEFLATED) as zout:
        for info in zin.infolist():
            part = data if info.filename == TAGS else zin.read(info.filename)
            zout.writestr(info, part)
# The nostore package: the presentation's p:smartTags, its relationship, the part and its content
# type override removed, each removal checked.
drops = {
    "ppt/presentation.xml": rb'<p:smartTags r:id="[^"]*"/>',
    "ppt/_rels/presentation.xml.rels": rb'<Relationship Id="[^"]*" Type="http://schemas.microsoft.com/office/2006/relationships/smartTags" Target="[^"]*"/>',
    "[Content_Types].xml": rb'<Override PartName="/ppt/smartTags/smartTags1.bin" ContentType="[^"]*"/>',
}
with zipfile.ZipFile(f"{stage}/deck-files.pptx") as zin, \
        zipfile.ZipFile(f"{stage}/deck-files-nostore.pptx", "w", zipfile.ZIP_DEFLATED) as zout:
    for info in zin.infolist():
        if info.filename == TAGS:
            continue
        part = zin.read(info.filename)
        if info.filename in drops:
            part, n = re.subn(drops[info.filename], b"", part)
            if n != 1:
                sys.exit(f"{info.filename}: expected one match to remove, found {n}")
        zout.writestr(info, part)
PY
job_name="typeslides-deck-files-$$"
job="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job_name"
mkdir -p "$job"
for name in $cases; do cp "$stage/$name.pptx" "$job/"; done
start=$(date +%s)
typeslides_ppt_locked /bin/bash -c '
  here="$1"; job="$2"; job_name="$3"; shift 3
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  . "$here/../wait-written.sh"
  opens="$job/opens.tsv"
  : > "$opens"
  for name in "$@"; do
    said=$("$here/../open/run.sh" "$job/$name.pptx" 2>&1 | tr "\t\n" "  ")
    printf "%s\t%s\n" "$name" "$said" >> "$opens"
    case "$said" in exit=0:*) ;; *) continue ;; esac
    typeslides_ppt_refuse_if_blocked "$name.pptx" "saved-$name.pptx" || exit 3
    typeslides_ppt_watch "$name.pptx" "saved-$name.pptx"
    TYPESLIDES_PPT_PENDING_OUTPUT="$job/saved-$name.pptx" typeslides_ppt_osascript 120 "$job/save-$name.out" \
      "$here/../diagram-cache/save_copy.applescript" "$job/$name.pptx" "$job/saved-$name.pptx" "$job_name"
    if [ $? -eq 124 ]; then
      echo "TIMEOUT saving $name: $(osascript "$here/../cancel-dialog.applescript" "$name.pptx" "saved-$name.pptx")"
      typeslides_ppt_close_left || exit 4
      continue
    fi
    wait_written "$job/saved-$name.pptx" || { echo "saved copy of $name not written; job folder kept: $job"; exit 1; }
    typeslides_ppt_close_left || exit 4
    said=$("$here/../open/run.sh" "$job/saved-$name.pptx" 2>&1 | tr "\t\n" "  ")
    printf "%s\t%s\n" "saved-$name" "$said" >> "$opens"
  done
' _ "$here" "$job" "$job_name" $cases || exit 1
echo "deck-files: $(( $(date +%s) - start )) s in PowerPoint"
dir="$(dirname "$out")"
args=()
for name in $cases; do
  args+=("$name=$stage/$name.pptx" "saved-$name=$job/saved-$name.pptx")
  [ -f "$job/saved-$name.pptx" ] && cp "$job/saved-$name.pptx" "$dir/saved-$name.pptx"
done
python3 -I "$here/read.py" "$out" "$job/opens.tsv" "${args[@]}"
rm -r "$job" "$stage"
