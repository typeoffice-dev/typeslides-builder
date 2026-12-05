#!/bin/bash
# Usage: prove.sh <clean.pptx> <report.json>
#
# Shows that the open check separates a package built to need repair from a clean one:
# make-broken.py writes the defective copies of the clean deck with the result each must
# get, run.sh opens them and the clean deck, and every result is compared with the
# expected one (the clean deck: ok). Exits 1 on any mismatch.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
clean="$1" report="$2"
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
python3 -I "$here/make-broken.py" "$clean" "$dir" >/dev/null || exit 2
cp "$clean" "$dir/clean.pptx"
printf 'clean.pptx\tok\n' >> "$dir/expected.tsv"
cut -f1 "$dir/expected.tsv" | sed "s|^|$dir/|" > "$dir/decks.txt"
"$here/run.sh" "$dir/decks.txt" "$report" --root "$dir" || exit 2
status=0
while IFS=$'\t' read -r name expected; do
  got=$(python3 -I -c 'import json,sys
r = json.load(open(sys.argv[1]))
print(next(d["result"] for d in r["decks"] if d["path"] == sys.argv[2]))' "$report" "$name")
  if [ "$got" = "$expected" ]; then
    echo "as expected: $name $got"
  else
    echo "MISMATCH: $name expected $expected, got $got"
    status=1
  fi
done < "$dir/expected.tsv"
exit $status
