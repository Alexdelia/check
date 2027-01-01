# check

Check runner in Rust on `cli-core`. Usage: `README.md`.

## Gate

- `check` (what the branch touched), `check --full` before a release
- without an installed `check`: `nix run . -- --full`
- in the sandbox: `nix flake check`

## Crates

| layer | crate |
|---|---|
| leaf | `capture finding hook policy rust setting shell source trace tree` |
| store | `verdict` |
| environment of a check | `environment` |
| what is opened, what must run | `workspace`, `plan` |
| how a tool gives a verdict, how a file is repaired | `judge`, `rewrite` |
| run, report, repair, hooks | `engine` |
| command line, `init list audit cache hook` | `cli` (package `check-cli`, binary `check`) |

## Rules

- a wrong pass is the worst bug: when unsure, run again
- a new thing that can change a result enters the key, with a test that changes it and expects a run
- tests run under `cargo nextest` (1 process per test) with `--config-file dx/rust/nextest.toml`; a missing program fails the test
- tests starting programs: `crate/*/tests/external_program/`
- a new preset: 1 file `crate/setting/preset/<name>.toml`, its packages in `[package] nix`; keys: `KEY_LIST` in `crate/setting/src/key_list.rs`
- every line printed goes through `cli-core`'s `ui`; no line without information
- no comment in code, no host path, no unnamed format placeholder
