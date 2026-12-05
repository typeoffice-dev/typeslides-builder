# Sourced by the probe scripts: `. "$probes/wait-written.sh"`, then `wait_written <file>...`.
# PowerPoint 16.114 finishes writing an export (`save as picture`, `save ... as save as PDF`) after
# the command returns, so a probe copies or reads a file only once it exists and its size holds
# across two reads a second apart. Returns 1, naming the file, when one is still missing, empty or
# growing after a minute.
wait_written() {
  local f size last tries
  for f in "$@"; do
    last=-1
    for tries in $(seq 1 60); do
      size=$(stat -f %z "$f" 2>/dev/null || echo 0)
      [ "$size" -gt 0 ] && [ "$size" -eq "$last" ] && break
      last=$size
      sleep 1
    done
    [ "$size" -gt 0 ] && [ "$size" -eq "$last" ] || { echo "not written: $f" >&2; return 1; }
  done
}
