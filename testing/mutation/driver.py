"""Runs the mutfuzz example over packages and restarts it after a case that aborted it.

Usage: python3 -I driver.py <mutfuzz-binary> <out-dir> <seed-from> <seed-to> <package>...

`mutfuzz` ends the process on a case over its time or memory cap. The driver reads the case in
progress from `<out-dir>/current.txt`, appends it to `<out-dir>/crashes.tsv` (package, seed,
exit status, the last of stderr), and starts the next seed. `<out-dir>/all-done` is written when
every package has run through its seeds. The environment is passed on (`MUTFUZZ_*`).
"""

import os
import subprocess
import sys


def main(args):
    if len(args) < 5:
        sys.exit(__doc__)
    exe, out, low, high, *packages = args
    low, high = int(low), int(high)
    os.makedirs(out, exist_ok=True)
    env = {**os.environ, "RUST_BACKTRACE": "0"}
    with open(os.path.join(out, "crashes.tsv"), "a") as crashes:
        for package in packages:
            seed = low
            while seed < high:
                run = subprocess.run(
                    [exe, out, str(seed), str(high), package],
                    stderr=subprocess.PIPE,
                    stdout=subprocess.DEVNULL,
                    env=env,
                )
                if run.returncode == 0:
                    break
                with open(os.path.join(out, "current.txt")) as current:
                    name, at = current.read().strip().split("\t")
                tail = run.stderr.decode(errors="replace")[-300:]
                crashes.write(f"{name}\t{at}\trc={run.returncode}\t{tail!r}\n")
                crashes.flush()
                seed = int(at) + 1
    with open(os.path.join(out, "all-done"), "w") as done:
        done.write("done\n")


if __name__ == "__main__":
    main(sys.argv[1:])
