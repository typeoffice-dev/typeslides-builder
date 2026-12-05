#!/bin/bash
# Usage: run.sh <decks.txt> <report.json> [--root <dir>] [--batch <n>]
#
# Opens every deck listed in decks.txt (one path per line) in PowerPoint for macOS through
# testing/powerpoint-probes/open and writes report.json (see README.md): PowerPoint's build,
# the commit, and each deck's SHA-256 and result (ok, REPAIR, TIMEOUT or ERROR). Paths under
# --root are recorded relative to it.
#
# PowerPoint is sandboxed, so each deck is copied into a job folder inside its container
# before it is opened, and the folder is removed once the deck opened cleanly. A deck that
# did not may still be opening in PowerPoint, and deleting it then raises an alert that
# blocks every later open, so its folder stays until a later run finds this run ended. Decks are opened in batches of
# --batch (default 10), each batch under the machine-wide lock $TYPESLIDES_POWERPOINT_LOCK
# (../powerpoint-probes/lib/powerpoint.sh), so a run never holds PowerPoint for long and never
# drives it while another run does. A deck that did not open cleanly is closed by name without
# saving; PowerPoint is never quit, and other open presentations are not touched.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
probe="$here/../powerpoint-probes/open/run.sh"
. "$here/../powerpoint-probes/lib/powerpoint.sh"
container="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint"

# Worker: opens each deck of one batch. Runs under the lock.
if [ "${1:-}" = "--worker" ]; then
  typeslides_ppt_lock "$@"
  batch="$2" results="$3" work="$4"
  while IFS=$'\t' read -r index deck; do
    job="$work/$index"
    mkdir -p "$job"
    name="$(basename "$deck")"
    sha=$(shasum -a 256 "$deck" | cut -d' ' -f1)
    if ! cp "$deck" "$job/$name"; then
      printf '%s\t%s\tERROR\t%s\n' "$deck" "$sha" "could not copy into $job" >> "$results"
      continue
    fi
    said=$("$probe" "$job/$name" 2>/dev/null | tr '\t\n' '  ')
    case "$said" in
      exit=0:*) result=ok ;;
      REPAIR:*) result=REPAIR ;;
      TIMEOUT*) result=TIMEOUT ;;
      *) result=ERROR ;;
    esac
    printf '%s\t%s\t%s\t%s\n' "$deck" "$sha" "$result" "${said% }" >> "$results"
    echo "$result: $deck" >&2
    if [ "$result" = ok ]; then
      rm -rf "$job"
    else
      # The probe closes its deck on every way out; what it could not close is closed here.
      typeslides_ppt_watch "$name"
      typeslides_ppt_close_left || echo "STUCK: $name is still open in PowerPoint" >&2
    fi
  done < "$batch"
  exit 0
fi

if [ $# -lt 2 ]; then
  echo "usage: run.sh <decks.txt> <report.json> [--root <dir>] [--batch <n>]" >&2
  exit 2
fi
list="$1" report="$2"
shift 2
root="" size=10
while [ $# -gt 0 ]; do
  case "$1" in
    --root) root="$2"; shift 2 ;;
    --batch) size="$2"; shift 2 ;;
    *) echo "unknown argument $1" >&2; exit 2 ;;
  esac
done

# The job folders of runs that have ended, left behind by decks that did not open cleanly.
for old in "$container"/open-*; do
  [ -d "$old" ] || continue
  pid="${old##*/open-}"
  case "$pid" in ''|*[!0-9]*) continue ;; esac
  ps -p "$pid" >/dev/null 2>&1 || rm -rf "$old"
done
work="$container/open-$$"
mkdir -p "$work"
# The run's own files go at exit; a job folder left by a deck that did not open stays.
trap 'rm -f "$work"/results.tsv "$work"/all.tsv "$work"/batch-*; rmdir "$work" 2>/dev/null' EXIT
results="$work/results.tsv"
: > "$results"
grep -v '^[[:space:]]*$' "$list" | awk '{ printf "%d\t%s\n", NR, $0 }' > "$work/all.tsv"
split -l "$size" "$work/all.tsv" "$work/batch-"
locked=0 batches=0
for batch in "$work"/batch-*; do
  t0=$(date +%s)
  typeslides_ppt_locked "$0" --worker "$batch" "$results" "$work"
  locked=$((locked + $(date +%s) - t0))
  batches=$((batches + 1))
done
echo "PowerPoint driven for ${locked}s in $batches batch(es), lock waits included" >&2
python3 -I "$here/report.py" write "$results" "$report" --tool powerpoint-open ${root:+--root "$root"}
