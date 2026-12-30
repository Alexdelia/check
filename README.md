# check

One runner for every check of a repository. It replaces prek (or pre-commit) and `nix flake check`.

Status: `0.x`, not ready for production yet; `check.toml` can still change before `1.0`.

- runs only what the branch touched, and reuses every stored result whose inputs did not change
- results are keyed by content: the same work counts in every worktree, hook and command of the machine
- made for agents: 1 line when green, exact locations when red, whole logs on disk, `--json` for the rest
- 1 file, `check.toml`, and 46 presets

```
$ check
OK 3|0/3 CACHE 11 SKIP 1 2s 010ms

$ check
KO clippy 2s 310ms
error: crate/ui/src/a.rs:12:9: unused variable: `x` [unused_variables]
log: /tmp/check-1000/log/2026-12-25T18:45:17+01:00_check_4242/clippy.log
KO 2|1/3 CACHE 11 SKIP 1 2s 350ms clippy
```

`OK 3|0/3`: passed|failed/run. `CACHE`: proven before. `SKIP`: not concerned.

## Install

```sh
nix run github:Alexdelia/check -- --help
nix profile install github:Alexdelia/check
```

Home manager, for git hooks and editors that run outside of a dev shell:

```nix
{
  imports = [ inputs.check.homeModules.default ];
  programs.check.enable = true;
}
```

Linux only (`x86_64`, `aarch64`).

## Start

```sh
check init          # writes check.toml, translates .pre-commit-config.yaml
check --full        # every file
check hook install  # pre-commit, pre-push, commit-msg
```

After that, `check` is enough.

| want | command |
|---|---|
| what the branch touched | `check` |
| 1 check | `check clippy` |
| what 1 file or folder can affect | `check --file src/a.rs` |
| every file, every check but the `manual` ones | `check --full` |
| repair, then check again | `check --fix` |
| what would run, and why | `check --plan` |
| every finding of the last run | `check report --all` |
| 1 JSON document | `check --json`, `check report --json` |
| run again what is stored | `check --force clippy` |
| the index, or what 1 commit changed | `check --staged`, `check --commit HEAD~1` |
| every preset and its options | `check list --preset` |
| files a check reads without saying so | `check audit <name>` |
| size and cleanup of what is stored | `check cache`, `check cache clean --older-than 7d` |

Exit: `0` passed, `1` a check failed, `64` usage, `69` only programs are missing or `check report` finds no such run or 1 that has not ended, `71` git or the system failed, `73` file already there, `78` bad or missing `check.toml`, `129` `130` `143` stopped by a signal.

## check.toml

```toml
preset = ["nixfmt", "rustfmt", "typos"]  # presets used as they are
exclude = ["vendor/"]                    # files no check sees

[shell]
nix = true                               # run in the dev shell of flake.nix

[check.shellcheck]                       # a preset, tuned
argument = ["--shell=bash", "--enable=all"]

[check.clippy]
argument = ["--workspace"]
variant = [[], ["--all-targets"]]        # 1 run per entry, all must pass

[check.clippy-lib]                       # a second use of a preset
preset = "clippy"
argument = ["--lib", "--no-default-features"]

[check.scad]                             # any command, 1 result per file
command = ["scad-check"]
file = ["*.scad"]
input = []                               # reads nothing but the file

[check.module]                           # any command, 1 result for the project
command = ["nix", "build", "--no-link", ".#checks.x86_64-linux.module"]
input = ["*.nix", "flake.lock"]
stage = "push"

[check.format]                           # a formatter that only knows how to write
format = ["treefmt", "--no-cache"]
input = ["treefmt.toml"]
```

Top level: `base`, `check`, `exclude`, `extend`, `hook.fix`, `preset`, `shell.{nix,attribute,input}`, `timeout`.

| key of a check | meaning |
|---|---|
| `preset` | preset to start from, default the name of the check |
| `command` | program and arguments; `{file}`, `{root}`, `{variant}` are replaced |
| `format` | formatter that rewrites the files it is given |
| `fix` | command that repairs what `command` reports |
| `file` | files given to the command, 1 result each |
| `input` | files the command reads; `"recorded"`: traced instead of listed; needed with `file` or `format`, `[]` for none |
| `marker` | 1 run per folder holding a file of this name |
| `variant` | 1 run per list of arguments |
| `batch` | several files per process |
| `exclude` | files taken away from `file` and `input` |
| `argument`, `config` | arguments and configuration file of a preset |
| `limit`, `pattern`, `lint`, `profile`, .. | options of 1 preset, named in `check list --preset` |
| `directory` | where the command runs |
| `stage` | `commit`, `push`, `manual`, `message` |
| `env`, `pass_env` | variables set, variables let through from the caller |
| `cache` | `false`, or how long a pass is good: `"24h"` |
| `network` | the result depends on the outside world |
| `timeout`, `lane`, `after` | time limit, never at the same time, order |
| `slot` | most processor slots it takes; without it a cargo preset starts with 4 and takes free ones, 1/4 of them stay free |
| `parser` | how findings are read: a tool, `sarif`, or `{ pattern = ".." }` |
| `pass_exit`, `finding_exit`, `warning_fails` | what counts as passed and as found |
| `program` | other programs whose version matters |
| `description`, `hint`, `enable` | text, text under a failure, on or off |

Without `file` and `input` the whole repository is the input: slower, never wrong. An unknown key is an error with the closest name.

Patterns: `*.md` matches at any depth, `dx/**` and `/README.md` start at the root, `vendor/` is a folder, `!x` takes away.

## How it decides

A result is reused only when all of this is the same: content of the inputs, configuration files the tool finds, arguments, programs, variables, dev shell. Times and paths do not count.

- the environment of a check is built, never the caller's: a variable it needs goes in `pass_env`
- a file that moves during the run: judged again, 3 times at most, then `KO` with the names of the files that keep changing
- a check that changes, removes or renames a file git tracks is `KO` and names it; only a formatter, a `fix`, or a file taken away from its input may change
- a tracked file that changed beside a run is never blamed on a guess: once the check passed it runs 1 more time, watched by `strace`, 30 s at most, or alone in its own copy of the files. The watched run only tells who wrote the file, never whether the check passes. Somebody else wrote it: the result counts and is stored. Is the writer not known (the check read the file, the file changed in both runs, a run over 30 s, a cargo check, no `strace`), the result counts with a warning and is not stored
- a file that came and went in a folder that can hold inputs costs 1 more run, so an input that was there only for a moment gives no pass; a check that does this itself in each run costs it once. Cargo checks are left out of this
- a check that writes its own inputs again with the same content is asked once more, then left alone; one that only opens them for writing is not stored
- when any file moves during the run, the files answered from the store are compared again too
- each result is stored when it ends: a run that is stopped or out of time loses only what was not judged, its last lines name the failures known so far
- a failure is stored only when a compiler, a linter or a test judged a source: a failed build script, a missing target, a linker or a download is told and tried again next time
- a tool that fails the same way for each of 4 files tried alone is broken: its error is told once, no file is blamed
- a file that failed together with others is judged again once any of them changes
- a Rust file that nothing compiles is `KO`: `compiled by nothing: src/a.rs`
- Rust tests: 1 result per test binary, only binaries whose inputs changed run again
- the same work asked twice at the same time runs once, the second waits for it, as long as the first one may take; a run that waits for another one says so after 10 s. A time out of the first is no answer for a run that may wait longer

Which Rust file counts as compiled by nothing: git tracks it, it lies in `src/` or `tests/` of a package that a cargo check builds, and no cargo check of the project (clippy, tests, coverage, docs) read it. Examples, benches, build scripts, test fixtures (`tests/ui/x.rs`), packages no check builds, files a source takes with `include!`, and modules behind a `cfg` (`#[cfg(..)]` before it or `#![cfg(..)]` at the top of its file) of the platform or the compiler (`windows`, `target_os`, `loom`, ..: every name but `feature`, `test` and the like) or inside a macro (`cfg_windows! { mod a; }`) are left alone. Nothing is said while a cargo check did not run or did not pass. A touched file ends `check` with `1`; `check --full` lists all of them, `check doctor` those of the last whole run. To accept 1: `input = ["**", "!src/a.rs"]` in a cargo check, or the top level `exclude`.

## Speed

A Rust workspace of 22 test binaries, 27 checks with clippy and 100% coverage, 8 processors, 1 run each.

| case | `check` | `nix flake check` | `prek`, pre-push |
|---|---|---|---|
| cold | 75 s | 150 s | 129 s |
| nothing changed | 0.05 s | | 60 s |
| 1 Rust line, small crate | 2.8 s | 113 s | |
| 1 Rust line, crate most others use | 25 s | 113 s | |
| 1 line in `README.md` | 9 s | 21 s | |

## Hooks

- `pre-commit` judges the index, repairs formatting and stages it again (`[hook] fix = false` to refuse)
- `pre-push` judges the last commit of each pushed branch; normally everything is stored already
- a hook that was there before is kept and runs first
- a dev shell can install them: `shellHook = "check hook install";`
- coming from prek: `prek uninstall` first

## Nix

```nix
{
  devShells.x86_64-linux.default = pkgs.mkShell {
    packages = [ inputs.check.packages.x86_64-linux.default ]
      ++ inputs.check.lib.package { inherit pkgs; file = ./check.toml; };
    shellHook = "check hook install";
  };

  checks.x86_64-linux.default = inputs.check.lib.check {
    shell = self.devShells.x86_64-linux.default;
    src = ./.;
    vendor = craneLib.vendorCargoDeps { src = ./.; };
    argumentList = [ "--skip" "nix-flake" ];
  };
}
```

- `lib.package`: the programs behind the presets of a `check.toml`; the Rust toolchain stays yours
- `lib.check`: `check --full --offline` in the sandbox; presets that call nix must be skipped there
- CI: `nix develop -c check --full`
- the version of `check` found in the dev shell wins over the one that was started

## Known limits

Not seen, so a stored result can be too old. `check audit <name>` finds most of them, `input` closes them:

- a file read by a custom command outside of its `input`
- a file named only by a variable, or inside a shell string
- a script or program behind the script a command names: what it starts, and the git history it reads; the word `git` in a `Makefile`, `justfile`, `Rakefile`, `package.json` that the command runs is seen
- a dev shell that reads its flake as a whole: a bare `./.`, `self.rev`, `readDir ./.`; `[shell] input` closes it, and `--force` builds the shell again. A path joined to `self` or `./.` is seen; one joined to a value that is not understood takes every file, so the shell is built again after each edit: `[shell] input` closes that too
- a Rust test that reads files or starts programs of a package it does not depend on; every document of the repository (`*.md`, `LICENSE`, `check.toml`, ..) is an input of every test, and of the doctests once a package holds one
- a Rust test that reads the text of a compiled source of another package: an edit that leaves its own binary the same, a comment, does not run it again
- a proc macro that reads files outside of the package it is used in, without telling cargo
- a tool behind a mise, asdf or volta shim, or rebuilt under the same version
- files ignored by git (`.env`, generated code) and files outside of the repository; a build of a cargo preset that reads one is not stored and names it, a path dependency outside of the repository is compared, with its own path dependencies and workspace

Also:

- `input = "recorded"` costs 80 to 300 ms per traced command, and does not see permission bits other than execute, nor extended attributes
- `--fix`: an edit made by an editor in the same microseconds can be lost; extended attributes of a repaired file are lost
- a commit hook lists the index a last time right before it ends, and refuses the commit when it is no longer the judged one; a `git add` in the 2 to 20 ms between that and git reading the index is committed unjudged
- cache folder deleted right after a SIGKILL inside `--fix`: drafts stay beside the files, delete `.check-<digits>-*`
- a waiting run suspended with ctrl+z holds the others back until `fg`
- after SIGKILL of `check`, the tool it was running goes on to its end

## License

GPL-3.0-only. Built on [cli-core](https://github.com/Alexdelia/cli-core).
