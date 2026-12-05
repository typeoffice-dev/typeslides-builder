# Mutation run of the readers

`crates/typeslides-doc/examples/mutfuzz/` (a module per concern: the mutations of the parts, the archive and the records, the values they use, the readers they run) mutates a package and runs the import, repair and
merge readers on the result in one process. It finds a panic, an arithmetic overflow, a case
that runs past a time cap and one that holds more than a memory cap. Every package is an
argument; nothing here names a corpus.

Build it with overflow checks and optimisation, so arithmetic that wraps in a release build
panics and a case takes seconds:

```bash
CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_DEV_OVERFLOW_CHECKS=true \
  cargo build -p typeslides-doc --example mutfuzz
```

Run it over packages with the driver, which restarts it after a case that ended the process:

```bash
python3 -I testing/mutation/driver.py target/debug/examples/mutfuzz /tmp/mutation 0 150 \
  testing/corpus/decks/poi/*.pptx testing/package-files/binary/*.ppt
```

Several drivers may run at once, each with its own `<out-dir>` and its own share of the packages.

The out directory holds `failures.tsv` (package, seed, stage, mutation, panic message and
place), `crashes.tsv` (the cases that hit a cap), `stats.tsv` (per stage, the cases that
succeeded and the ones refused with an error) and `all-done`. To run one case again, give
`mutfuzz` the same package and the seed range `<seed> <seed + 1>`, with `MUTFUZZ_TRACE` set to see
each stage and its time and `MUTFUZZ_SAVE=<dir>` to keep the mutated package.

The header of `mutfuzz/main.rs` lists the stages, the mutation kinds and the environment variables
(`MUTFUZZ_TIME_CAP_SECS`, `MUTFUZZ_MEMORY_CAP_MIB`, `MUTFUZZ_KINDS`, `MUTFUZZ_PARTS`,
`MUTFUZZ_SETTINGS`, `MUTFUZZ_LITERAL`, `MUTFUZZ_RAW`, `MUTFUZZ_TRACE`, `MUTFUZZ_SAVE`). A case
that ends in an error is no finding: an error is how a reader refuses a package it cannot read.
A finding is a panic or a case over a cap.
