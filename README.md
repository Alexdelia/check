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

Linux only (`x86_64`, `aarch64`). It needs git 2.30 or newer, and the programs its checks name.

## Start

```sh
check init          # writes check.toml, translates .pre-commit-config.yaml
check --full        # every file
check hook install  # pre-commit, pre-push, commit-msg
```

After that, `check` is enough.

`check init` writes every hook that `.pre-commit-config.yaml` chose:

- its program is missing: the check is written all the same, and fails with the way to get the program
- it cannot be translated (docker, `fail`, a pattern over several lines, a script that reads `PRE_COMMIT_*`, a hook of another repository whose command is not known here): 1 warning, and its name in a comment of `check.toml`
- a hook of a wrong shape (`args` is a map): the same, the other hooks are written, exit `1`
- a file that is no YAML: nothing is written, its line and column are told, exit `78`
- its command writes files (`dart format`, `uv run black`, `sed -i`, `bash -c 'black .'`, codespell with `write-changes` in its configuration, ..): a `format` when it is given files, otherwise the same command that only judges; without one, 1 warning. A script that writes is not recognized
- its `additional_dependencies` (plugins of flake8, types for mypy, ..): not installed, named in 1 warning and in a comment of `check.toml`; without them the tool judges less
- its file type, `types: [shell]`: the names pre-commit knows for it; scripts without extension are named in 1 warning
- its own command: `input = ["**"]`, every file counts; name the files it reads to run it less often
- other presets that fit the repository are told, not written
- without nix on the machine: no `[shell]`, the programs of the terminal, and 1 warning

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
| settings kept elsewhere | `check --config dx/check.toml`, or `CHECK_CONFIG=dx/check.toml` |
| files a check reads without saying so | `check audit <name>` |
| size and cleanup of what is stored | `check cache`, `check cache clean --older-than 7d` |

Exit: `0` passed, `1` a check failed or `check init` did not understand a hook, `64` usage, `69` only programs are missing (git too, or it is too old), or `check report` finds no such run or 1 that has not ended, `71` git or the system failed, `73` file already there, or neither the temporary folder nor the cache can be written, `74` cannot write what was asked for (a log that cannot be written is a warning, the verdict stays), `78` bad or missing `check.toml`, `129` `130` `143` stopped by a signal. The same problem ends every command with the same code.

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

Top level: `base`, `check`, `exclude`, `extend`, `hook.fix`, `minimum_version`, `preset`, `shell.{nix,attribute,input}`, `timeout`.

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

`minimum_version = "0.2.0"`: an older `check` stops there and says so, before it reads anything else. `extend` and `config` take a path relative to the root, or one outside of the repository.

A check with `enable = false` stays in `check list` and counts as `SKIP`; `--skip` takes its name, `check <name>` refuses it.

`rustfmt` judges the files `cargo fmt --all` formats, each with the edition of its package: every target of the workspace and of its path dependencies, and the modules they name. Left out: a `.rs` file no `mod` leads to, a file git ignores (the modules it names are judged), and a package outside of the workspace. For such a package, add a second check with `preset = "rustfmt"`, `directory = "fuzz"` and `file = ["fuzz/**/*.rs"]`; without `file` it judges the path dependencies of `fuzz` again, mostly the main package. `file = ["*.rs"]` takes every file. Without a `Cargo.toml`, or in a package `cargo fmt` refuses because it has no target, or a target or `mod` without a file, it is every `.rs` file. A file that `ignore` or `format_generated_files` in `rustfmt.toml` leaves out is `OK`, with a `rustfmt` that knows these keys. The `rustfmt.toml` nearest to a file decides, for `ignore` too; `cargo fmt` takes the one nearest to the target. A file that packages of 2 editions share is judged with the newest.

Patterns: `*.md` matches at any depth, `dx/**` and `/README.md` start at the root, `vendor/` is a folder, `!x` takes away.

## Where the settings are

`check.toml` in the root of the repository. 1 other file can be named, first match wins:

1. `--config <path>`, from the current folder
2. `check.toml` of the root
3. `CHECK_CONFIG=<path>`, from the root; set beside a `check.toml` of the root it is an error, a hook then takes the root file

Only the place changes: every path and pattern in the file still starts at the root, moving it keeps what is stored. A `check.toml` in a sub folder is not read, `check` names it. The run reads the file from what it judges: the index for a commit, the commit for a push. A file git ignores, or outside of the repository, is read from the disk; nothing tells what it held at the base, so every file is in scope. The same goes, check by check, for a configuration file a tool finds there; once it is gone, the check judges every file until 1 whole run passed, and again on a branch with files that run did not judge. A file of a submodule is read from the commit recorded for the submodule; a link that leaves the repository and comes back counts as the file it leads to.

`check init --config dx/check.toml` writes it there, `check hook install --config dx/check.toml` writes the path in the hooks: an editor that commits has no `CHECK_CONFIG`.

| the settings | by hand | in a hook |
|---|---|---|
| nowhere, and never were | `78` | passes, 1 line |
| named, not there | `78` | `78`, names the commit that removed it; on a branch that never had it, `check.toml` of the root with a warning, or passes with 1 line |
| written, `git add` forgotten | read; `78` with `--staged` | `78`; the same for a file named by `extend` or `config` |
| removed by the commits judged | `78` | `78` |
| a link to nothing, or a folder | `78` | `78` |
| only in a sub folder | `78`, names it | `78`, names it |
| only named by `CHECK_CONFIG` | read | `78`: `check hook install --config <path>`, once a run by hand read it; a file of the nix store cannot be named there |
| without any check | warning | `78` |

## How it decides

A result is reused only when all of this is the same: content of the inputs, configuration files the tool finds, arguments, programs, variables, dev shell. Times and paths do not count.

- the environment of a check is built, never the caller's: a variable it needs goes in `pass_env`
- a file that moves during the run: judged again, 3 times at most, then `KO` with the names of the files that keep changing
- a check that changes, removes or renames a file git tracks is `KO` and names it; only a formatter, a `fix`, or a file taken away from its input may change
- a tracked file that changed beside a run is never blamed on a guess: once the check passed it runs 1 more time, traced, 30 s at most, or alone in its own copy of the files. The watched run only tells who wrote the file, never whether the check passes. Somebody else wrote it: the result counts and is stored. A check with `input = "recorded"` is traced anyway and needs no second run. Is the writer not known (the check read the file, the file changed in both runs, a run over 30 s, a cargo check, no trace possible), the result counts with a warning and is not stored
- a commit that is judged in a copy of the files, because the disk holds something else: what lies beside or above the repository (`../typos.toml`, a file named `../rule`) is not beside the copy. The result counts with a warning that names the file, and is not stored: the next run in the repository judges with it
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
- results lie in `~/.cache/check` (`XDG_CACHE_HOME`, `CHECK_CACHE_DIR`); without a home that can be written, in the `.git` folder, and the copies of a commit that is judged in the temporary folder (`TMPDIR`, or `/tmp` and `/var/tmp` when that lies in a repository); without both, nothing is stored and 1 warning says so

Which Rust file counts as compiled by nothing: git tracks it, it lies in `src/` or `tests/` of a package that a cargo check builds, and no cargo check of the project (clippy, tests, coverage, docs) read it. Examples, benches, build scripts, test fixtures (`tests/ui/x.rs`), packages no check builds, files a source takes with `include!`, and modules behind a `cfg` (`#[cfg(..)]` before it or `#![cfg(..)]` at the top of its file) of the platform or the compiler (`windows`, `target_os`, `loom`, ..: every name but `feature`, `test` and the like) or inside a macro (`cfg_windows! { mod a; }`) are left alone. Nothing is said while a cargo check did not run or did not pass. A touched file ends `check` with `1`; `check --full` lists all of them, `check doctor` those of the last whole run. To accept 1: `input = ["**", "!src/a.rs"]` in a cargo check, or the top level `exclude`.

## Repair

A check without `--fix` changes no file: a preset switches off what a configuration file asks for (`fix = true` of ruff), and a tool that rewrites `Cargo.lock` works on its own copy.

`--fix` and the commit hook write plain text only:

- not judged by `final-newline` and `trailing-space`, never written: a file git holds for `binary`, or for `-text` with a filter (git-lfs), and one whose name or first bytes say PDF, image, archive, ..
- judged, never written: a file with only `-text`, correct it by hand or `exclude` it
- never written: a file with control characters or that is not UTF-8 (UTF-16, Latin-1)
- never written: a file with the git attribute `working-tree-encoding`; `final-newline` and `trailing-space` do not judge it, the other built-in checks judge the text git stores
- a `format` or `fix` command is given only the files that may be written; one that chooses its files itself (clippy, a check by folder) is not held back
- kept: a byte order mark, CR LF line ends, the 2 spaces that break a line in Markdown
- never written: the folders of version control systems (`.git`, `.jj`, `.hg`, `.svn`, ..), at any depth; files that git tracks there are judged
- `final-newline` and `trailing-space` leave out patches and snapshots (`*.patch`, `*.diff`, `*.snap`, `*.golden`, ..), `trailing-space` also `*.csv` and `*.tsv`

## When something is missing

- a program: the check fails with the command that installs it (`uv tool install ruff`), or the package to add to the dev shell
- the interpreter in the first line of a script, also behind `env`: named, with the line to write or the program to install
- a temporary folder that can be written: 1 error, set `TMPDIR`
- few open files allowed (`ulimit -n`): `check` raises its own soft limit, a command keeps the one you set; with a low hard limit fewer checks run at the same time, the verdicts are the same
- output that is not text: `<binary, 3000 bytes>`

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
- `commit-msg` judges the message with the settings of the index
- `pre-push` judges the last commit of each pushed branch; normally everything is stored already
- a hook that was there before is kept and runs first
- a dev shell can install them: `shellHook = "check hook install";`
- settings outside of the root: `check hook install --config <path>`; `check hook status` shows the path, a later `check hook install` keeps it on every branch, `check hook install --config check.toml` goes back to the root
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

- `check` traces by itself, no `strace` is needed: Linux 5.9 or later, x86_64 or aarch64. Where it cannot (an older kernel, a container that forbids `seccomp`, `check` inside of a traced `check`) the result counts, a check with `input = "recorded"` is not stored, and 1 warning, `check doctor` and `--plan` say why
- a traced program gets no rights of another user (`sudo`, `ping` with file capabilities), no `io_uring`, and cannot trace or filter others. A check that needs one of these is run once more without a trace and that result counts, not stored; it is remembered and runs without a trace for 1, 2, 4, 8, then 16 runs before it is traced again; `check --force <name>` traces it at once. A check whose program asks for `io_uring` (node) runs 2 times, traced and without a trace, each time it has to run. The same result both times is stored, and every file of the repository counts as its input, because the traced run may read less; a file outside of it that is read only with `io_uring` is not seen. Another result only without a trace counts, is not stored, and says so. A listed `input` runs such a check once
- what a command leaves running is ended after it and named: `left running: postgres (pid 4711), ended`. What ends by itself within 100 ms, and the helpers of `multiprocessing` in Python, are not named. A daemon that made its own session is found only when the check is traced
- `input = "recorded"` costs about 2 ms per process a check starts, up to 4 times the time of a parallel `make` of tiny files and up to 10 times that of a program that only opens or looks at files; it does not see permission bits other than execute, nor extended attributes, nor the time of a file. A check that reached for a port or socket where nobody listened is not stored. A check that reaches its time limit while traced runs once more without a trace, unless it just waited. A failed check that the trace slowed by more than about 2 s says so: a listed `input` runs it without a trace
- `input = "recorded"` is a record, no protection: a program that rewrites the text of a path, or changes the working folder, in one thread while another thread opens a file can hide that file
- `--fix`: an edit made by an editor in the same microseconds can be lost; extended attributes of a repaired file are lost
- a commit hook lists the index a last time right before it ends, and refuses the commit when it is no longer the judged one; a `git add` in the 2 to 20 ms between that and git reading the index is committed unjudged
- cache folder deleted right after a SIGKILL inside `--fix`: drafts stay beside the files, delete `.check-<digits>-*`
- a waiting run suspended with ctrl+z holds the others back until `fg`
- after SIGKILL of `check`, a traced tool is ended too, one that is not traced goes on to its end

## License

GPL-3.0-only. Built on [cli-core](https://github.com/Alexdelia/cli-core).
