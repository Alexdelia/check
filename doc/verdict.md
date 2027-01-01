# From a run to a verdict

## A file that moves during the run

- a tracked file that changed beside a run is never blamed on a guess: once the check passed it runs 1 more time, traced, 30 s at most, or alone in its own copy of the files. The watched run only tells who wrote the file, never whether the check passes. Somebody else wrote it: the result counts and is stored. A check with `input = "recorded"` is traced anyway and needs no second run. Is the writer not known (the check read the file, the file changed in both runs, a run over 30 s, a cargo check, no trace possible), the result counts with a warning and is not stored
- a file that came and went in a folder that can hold inputs costs 1 more run, so an input that was there only for a moment gives no pass; a check that does this itself in each run costs it once. Cargo checks are left out of this
- a check that writes its own inputs again with the same content is asked once more, then left alone; one that only opens them for writing is not stored, nor is one with `input = "recorded"` that writes what it read, same content or not
- when any file moves during the run, the files answered from the store are compared again too

## A commit that is judged in a copy

A commit is judged in a copy of its files when the disk holds something else. What lies beside or above the repository (`../typos.toml`, a file named `../rule`) is not beside the copy. The result counts with a warning that names the file, and is not stored: the next run in the repository judges with it.

## A Rust file that nothing compiles

It counts as compiled by nothing when git tracks it, when it lies in `src/` or `tests/` of a package that a cargo check builds, and when no cargo check of the project (clippy, tests, coverage, docs) read it. Examples, benches, build scripts, test fixtures (`tests/ui/x.rs`), packages no check builds, files a source takes with `include!`, and modules behind a `cfg` (`#[cfg(..)]` before it or `#![cfg(..)]` at the top of its file) of the platform or the compiler (`windows`, `target_os`, `loom`, ..: every name but `feature`, `test` and the like) or inside a macro (`cfg_windows! { mod a; }`) are left alone. Nothing is said while a cargo check did not run or did not pass. A touched file ends `check` with `1`; `check --full` lists all of them, `check doctor` those of the last whole run. To accept 1: `input = ["**", "!src/a.rs"]` in a cargo check, or the top level `exclude`.
