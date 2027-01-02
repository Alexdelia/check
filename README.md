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
- it cannot be translated (docker, `fail`, `pygrep` over several lines, a script that reads `PRE_COMMIT_*`, a hook of another repository whose command is not known here): 1 warning, and its name in a comment of `check.toml`
- a hook of a wrong shape (`args` is a map): the same, the other hooks are written, exit `1`
- a file that is no YAML: nothing is written, its line and column are told, exit `78`
- its command writes files (`dart format`, `uv run black`, `sed -i`, `bash -c 'black .'`, codespell with `write-changes` in its configuration, ..): a `format` when it is given files, otherwise the same command that only judges; without one, 1 warning. A script that writes is not recognized
- its `additional_dependencies` (plugins of flake8, types for mypy, ..): not installed, named in 1 warning and in a comment of `check.toml`; without them the tool judges less
- its `files` and `exclude`: `{ regex = ".." }`, word for word, those for every hook too; one Python cannot read: as a hook of a wrong shape. Dropped with `pass_filenames: false`, where they only say when the hook runs: the `exclude` of the whole file then stands in each other check, no more at the top, when such a hook becomes a check file by file. `files: ^$`: the hook is off, 1 warning and its name in a comment
- its file type, `types: [shell]`: the names pre-commit knows for it, those of the preset when they hold every file here; scripts without extension, files a preset cannot judge, those it leaves out by itself (`*.csv`, `*.snap`, ..) and those it judges only when `file` names them (`*.md` for `ruff-format` and `biome`) are named in 1 warning each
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
exclude = ["vendor/"]                    # files no check is given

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

[check.module]                           # any command, 1 result for the project, what it reads is traced
command = ["nix", "build", "--no-link", ".#checks.x86_64-linux.module"]
stage = "push"

[check.format]                           # a formatter that only knows how to write
format = ["treefmt", "--no-cache"]
input = ["treefmt.toml"]
```

Top level: `base`, `check`, `exclude`, `extend`, `hook.fix`, `minimum_version`, `preset`, `shell`, `timeout`.

| key of a check | meaning |
|---|---|
| `preset` | preset to start from, default the name of the check |
| `command` | program and arguments; `{file}`, `{root}`, `{variant}` are replaced |
| `format` | formatter that rewrites the files it is given |
| `fix` | command that repairs what `command` reports |
| `file` | files given to the command, 1 result each. On a preset: these names instead of its own; scripts it finds by their first line stay, below the folders named. `{ regex = ".." }` keeps of them only what matches |
| `input` | needed with `file` or `format`: the files the command reads beside its own, `[]` for none. Without them what a command reads is traced by itself, and `input` names files that count too. `"!log/"` never counts, even when read, `"!~/.cache/app/"` the same below the home; alone: every other file counts, a preset keeps its own. The last pattern that matches a file decides: `["!**", "rule.toml"]` counts only `rule.toml`, `["!gen/", "*.py"]` takes `gen` away but for its `.py` files. What always counts: the configuration of a preset, and a file the command names in its words, its program first, unless a pattern without a wildcard (`"!walk.sh"`, `"!tool/"`) takes it away |
| `marker` | 1 run per folder holding a file of this name |
| `variant` | 1 run per list of arguments |
| `batch` | several files per process |
| `exclude` | files no tool is given, by pattern or `{ regex = ".." }`. One it reads all the same still counts, `input = ["!.."]` ends that. Here and in `file` too the last pattern that matches a file decides: `["old/", "!old/kept.sh"]` keeps 1, and a `!` wins over every regex. Without effect on a `command` without `file` |
| `argument`, `config` | arguments and configuration file of a preset |
| `limit`, `pattern`, `lint`, `profile`, .. | options of 1 preset, named in `check list --preset` |
| `directory` | where the command runs |
| `stage` | `commit`, `push`, `manual`, `message` |
| `env`, `pass_env` | variables set (`{root}`, `{tmp}` are replaced), variables let through from the caller by name or pattern |
| `cache` | `false`, or how long a pass is good: `"24h"`; it ends up to a 16th of that time earlier. `true` or a time is your promise that the result depends on nothing `check` cannot see: it is stored also without a trace and after the command used the network |
| `network` | the result depends on the outside world |
| `timeout`, `lane`, `after` | time limit, never at the same time, order. `after` orders only: a file an earlier check made and you deleted (or a fresh clone lacks) is not made again while that check is stored. Let the later command make it, or give the earlier one `cache = false` |
| `slot` | most processor slots it takes; without it a cargo preset starts with 4 and takes free ones, 1/4 of them stay free |
| `parser` | how findings are read: a tool, `gcc` for `path:line: text`, `github`, `json`, `sarif`, or `{ pattern = ".." }`; `raw` reads none |
| `pass_exit`, `finding_exit`, `warning_fails` | what counts as passed and as found |
| `program` | other programs whose version matters |
| `description`, `hint`, `enable` | text, text under a failure, on or off |

```toml
[check.spelling]
preset = "typos"
file = ["*.md", { regex = '^doc/' }]          # *.md, and below doc/

[check.ruff]
file = [{ regex = '^src/' }]                  # the files of the preset (of a command: all), only below src/
exclude = ["old/", { regex = '_pb2\.pyi?$' }]  # each entry takes away alone
```

`regex` is Python's syntax, searched in the path from the root, as pre-commit does. Every regex of `file` must match. One that takes too long on a path: the file is judged, never repaired, 1 warning.

A `command` without `file` and `marker` is traced: it runs again when something it read has changed, a file, a folder it listed, a program, a variable, nothing else. It runs also when `input` leaves it no file. With `marker`, and without `input`, the whole repository is the input: slower, never wrong. An unknown key is an error with the closest name.

Without `parser` the exit code alone decides. When it is bad, `check` looks in the output for places in files of the repository and shows them like findings. A path that may be two files names both. An error line without a place, or a place without a message, is shown with the end of the output below them. `+3 more in the log` are places it could not match, lines of a log that hold a place, and files only named. A check that passes while its output holds SARIF or GitHub annotations warns and names the `parser` that makes them count.

With `parser = "json"` an object counts when it has a message and a line or a path, or when it says that it failed; one that says it passed does not. A report with findings `check` cannot read is no verdict.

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

## Where the programs come from

Without `[shell]` a check finds its programs as your terminal does: the environment of the project (`.venv`, ..), then the `PATH`. uv, poetry and pip need no line. `[shell]` takes them from 1 place for everybody:

| tool | `[shell]` |
|---|---|
| mise | `command = ["mise", "exec", "--"]` |
| direnv | `command = ["direnv", "exec", "."]` |
| devenv | `command = ["devenv", "shell", "--"]` |
| devenv in a flake | `command = ["nix", "develop", "--no-pure-eval", "--command"]` |
| flox | `command = ["flox", "activate", "--"]` |
| pixi | `command = ["pixi", "run", "--"]` |
| conda | `command = ["conda", "run", "--prefix", "./env"]` |
| micromamba | `command = ["micromamba", "run", "--prefix", "./env"]`, `pass_env = ["MAMBA_ROOT_PREFIX"]` |
| nix, flake | `nix = true` |
| nix, no flake | `nix = "shell.nix"` |

Any command that starts the program behind its words will do; it is asked as it stands, in the root, without a shell in between.

| key of `[shell]` | meaning |
|---|---|
| `command` | starts a program in the environment; not together with `nix` |
| `nix` | `true`: the dev shell of `flake.nix`; or a file such as `"shell.nix"` |
| `attribute` | another dev shell than the default one |
| `config` | `true`: the setting is written in nix, see [Nix](#nix) |
| `input` | more files that count for the dev shell of a flake |
| `pass_env` | variables of the caller the tool needs, beside `HOME`, `PATH`, `XDG_*`, proxies and its own (`MISE_*` for `mise`); a check sees them too when the command hands them on. What an active tool keeps for itself (`DIRENV_DIFF`, ..) goes only when it is named in full |

- a `command` or `shell.nix` is asked in every run (mise about 0.1 s, direnv 0.2 s, `shell.nix` 1 to 2 s), its answer is never stored: it goes through a file without a name, so nothing of it is left when `check` is killed. The `TMPDIR` of a `command` is its own and goes with the answer: a variable that names a file in it names nothing. The dev shell of a flake is kept until a file it names changes, or a preset or a program of `check.toml` does
- it approves nothing: `direnv allow`, `mise trust` stay yours. A tool that refuses or fails is `KO shell`, exit `1`, never the `PATH` instead
- the tool is not installed: a run by hand and a hook judge with the programs of the machine and say so above the last line; `--full`, and every run with `CI` set, end with `69`. The same for a check that is nix itself (`nix-flake`, `nix-build`) without nix: left out and named
- a hook asks a `command` in the worktree, as direnv approves by path; when `.envrc`, `mise.toml`, a lock file or a file of the repository they name differs there from the commit, 1 warning
- `CHECK_SHELL=off` leaves `[shell]` out, `CHECK_SHELL=inherit` takes the environment `check` was started in

## How it decides

A result is reused only when all of this is the same: content of the inputs, configuration files the tool finds, arguments, programs, variables, dev shell. Times and paths do not count.

- the environment of a check is built from named parts, see [Environment of a check](doc/environment.md)
- a file that moves during the run: judged again, 3 times at most, then `KO` with the names of the files that keep changing. What counts as moved, and who is blamed: [doc/verdict.md](doc/verdict.md)
- a check that changes, removes or renames a file git tracks is `KO` and names it; only a formatter, a `fix`, or a file taken away from its input may change
- never stored: a command that chooses by its own last run (`pytest --lf`, `--sw`, `bats --filter-status`), one that used the network or a service, its own server on `127.0.0.1` too, without `cache = true`, one that wrote over what it had read. The reason is told once, with `-v`, `--plan` and in `check report`
- each result is stored when it ends: a run that is stopped or out of time loses only what was not judged, its last lines name the failures known so far
- a failure is stored only when a compiler, a linter or a test judged a source: a failed build script, a missing target, a linker or a download is told and tried again next time
- a tool that fails the same way for each of 4 files tried alone is broken: its error is told once, no file is blamed
- a file that failed together with others is judged again once any of them changes
- a Rust file that nothing compiles is `KO`: `compiled by nothing: src/a.rs`, see [doc/verdict.md](doc/verdict.md#a-rust-file-that-nothing-compiles)
- Rust tests: 1 result per test binary, only binaries whose inputs changed run again
- the same work asked twice at the same time runs once, the second waits for it, as long as the first one may take; a run that waits for another one says so after 10 s. A time out of the first is no answer for a run that may wait longer
- which files there are is remembered per worktree and `git` program: `git status` is asked only about names not seen before, and as a whole after an update of `check`, after a change of `.gitignore` or of the git configuration, in a repository with another one inside that is no submodule, and on a file system that is not local (NFS, FUSE). `check --force` asks for everything again, `check doctor` compares both, row `listing`
- `TMPDIR` of a check is an empty folder, the same one in each run of a check in a worktree, a second one while 2 runs go at the same time; its rights are set again before each run
- Python keeps the time of a source in whole seconds: bytecode, and the files mypy remembers in its cache, written in the second of an edit are removed before a check runs
- results lie in `~/.cache/check` (`XDG_CACHE_HOME`, `CHECK_CACHE_DIR`); without a home that can be written, in the `.git` folder, and the copies of a commit that is judged in the temporary folder (`TMPDIR`, or `/tmp` and `/var/tmp` when that lies in a repository); without both, nothing is stored and 1 warning says so

## Environment of a check

A check finds what the same command finds in your terminal: `HOME`, your git config, the folders of your tools, and the environment of a Python or Flutter project, active or not. `check doctor` tells which one is used. A variable it needs beside them goes in `pass_env`. In a commit that differs from the worktree, a check that would judge the code of the worktree, or change an environment of yours, is not judged.

All rules: [doc/environment.md](doc/environment.md)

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
- a hook that was there before is kept and runs first; files of prek, pre-commit and lefthook are replaced
- they start `check` from the `PATH`, else from the place it was installed from (`~/.cargo/bin/check`, `~/.nix-profile/bin/check`), so an update or a garbage collection of nix does not stop them
- a dev shell can install them: [Nix](#nix)
- settings outside of the root: `check hook install --config <path>`; `check hook status` shows the path, a later `check hook install` keeps it on every branch, `check hook install --config check.toml` goes back to the root
- coming from prek: `prek uninstall` first

Another hook manager sets `core.hooksPath`, and git then runs the hooks of that folder only:

| `core.hooksPath` | `check hook install` |
|---|---|
| the hook folder of git itself (`.git/hooks`, written by `git-hooks.nix`) | takes the line out and says so |
| any other folder (`.husky/_`, a global one) | refuses, exit `78`, prints the command that takes it out |

To keep the other manager, let it start `check` itself: `check hook run pre-commit`. husky writes the key again at each `npm install`: hooks of `check` that git does not run any more are named in every run by hand.

## Nix

`lib.build` makes a dev shell, a formatter and a check for `nix flake check` from the `check.toml` of the project:

```nix
{
  inputs.check.url = "github:Alexdelia/check";

  outputs = { self, nixpkgs, check }:
    let
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      gate = check.lib.build {
        inherit pkgs;
        src = ./.;
      };
    in
    {
      devShells.x86_64-linux.default = pkgs.mkShell { inputsFrom = [ gate.shell ]; };
      checks.x86_64-linux.check = gate.sandbox;
      formatter.x86_64-linux = gate.formatter;
    };
}
```

| argument | meaning |
|---|---|
| `pkgs`, `src` | needed: packages, root of the repository |
| `setting` | content of `check.toml`, written in nix |
| `shell` | dev shell `nix flake check` runs in, default `gate.shell` |
| `package` | other programs for a preset: `{ ruff = pkgs.ruff; }`, `null` for none |
| `hook` | `false`: the dev shell writes no git hook |
| `vendor` | vendored crates: `craneLib.vendorCargoDeps { src = ./.; }` |
| `argumentList` | arguments of `check` in `nix flake check`: `[ "--skip" "nix-flake" ]` |

- `gate.shell`: `check`, the programs behind the presets, the git hooks. The Rust toolchain stays yours. Entered from another repository it writes no hook there
- `gate.formatter`: `nix fmt` repairs with the checks that format, and only with them
- `gate.sandbox`: `check --full --offline` in the sandbox of nix; presets that call nix must be skipped there
- CI: `nix develop -c check --full`
- the version of `check` found in the dev shell wins over the one that was started

### The setting in nix

`check.toml` keeps 3 lines, the rest stands in the flake with the same keys:

```toml
[shell]
nix = true
config = true
```

```nix
gate = check.lib.build {
  inherit pkgs;
  src = ./.;
  setting = {
    preset = [ "nixfmt" "typos" ];
    check = {
      typos.config = ./typos.toml;
      data.command = [ pkgs.jq "--exit-status" "." "data.json" ];
    };
  };
};
```

- without the 3 lines nothing would be judged: `nix flake check` refuses, and so does `check`
- a dev shell that does not build: exit `78` with its cause and the file that holds the whole output
- a path below `src` is relative to the root, a package is its main program, `null` is a key that is not there
- a mistake is named by its key: `check.typos.arguments: unknown key 'arguments'`
- flake-parts: `imports = [ inputs.check.flakeModules.default ];`, then `perSystem.check.setting = { .. };`. A module of its own file: `check.lib.evalModule pkgs { src = ./.; imports = [ ./check.nix ]; }`
- without nix on the machine there is no setting to judge with: exit `69`, in a hook too

`lib.check` and `lib.package` of 0.1.0 still work, with a warning that names the new line; they go with the next release.

## Known limits

Not seen, so a stored result can be too old.

A check with `file`, `format` or `marker`, a preset, and any command where `check` cannot trace (below). `check audit <name>` finds most of them, `input` closes them:

- a file read by a command with `file`, `format` or `marker` outside of its `input`
- in the home, a configuration file of a tool `check` does not know, and what a git `include.path` leads to; the content of a folder of a tool (`PUB_CACHE`). The global version of pyenv, rbenv, asdf, mise, nvm, fvm and rustup is seen, the one of another version manager is not
- a file edited by hand in an installed Python package; the source of an editable install outside of the repository
- Hatch, tox or nox behind a `Makefile` or script beside a `.venv`: the packages they use are not compared
- a file named only by a variable, or inside a shell string
- a script or program behind the script a command names: what it starts, and the git history it reads; the word `git` in a `Makefile`, `justfile`, `Rakefile`, `package.json` that the command runs is seen
- a tool behind a mise, asdf or volta shim, or rebuilt under the same version
- files ignored by git (`.env`, generated code) and files outside of the repository; a build of a cargo preset that reads one is not stored and names it, a path dependency outside of the repository is compared, with its own path dependencies and workspace

Every check, when it runs in a dev shell or is one of Rust:

- a dev shell that reads its flake as a whole: a bare `./.`, `self.rev`, `readDir ./.`; `[shell] input` closes it, and `--force` builds the shell again. A path joined to `self` or `./.` is seen; one joined to a value that is not understood takes every file, so the shell is built again after each edit: `[shell] input` closes that too
- a file that changes what `[shell] command` gives and that `check` does not count: it counts `.envrc`, `mise.toml`, `pyproject.toml`, .., every lock file (`poetry.lock`, `Pipfile.lock`, `*-lock.json`, ..) but `Cargo.lock` and `pubspec.lock`, `requirements*.txt`, and the files they name by path. Not seen: one found by a loop, one in the home, one git ignores, the own file of a tool `check` does not know. `check --full` after such a change
- a Rust test that starts Python in a commit hook: an editable install shows it the code of the worktree
- a Rust test that reads files or starts programs of a package it does not depend on; every document of the repository (`*.md`, `LICENSE`, `check.toml`, ..) is an input of every test, and of the doctests once a package holds one
- a Rust test that reads the text of a compiled source of another package: an edit that leaves its own binary the same, a comment, does not run it again
- a proc macro that reads files outside of the package it is used in, without telling cargo

A command of your own without `file` and `marker` is traced, so nothing of the first list holds for it. Not seen there:

- a choice by the last run that a program makes inside of itself (`pytest.main(["--lf"])` in a script). `--lf`, `--sw`, `--sw-skip` and `bats --filter-status` are found in the words of each process, in `PYTEST_ADDOPTS` in files of arguments (`@file`) and in the configuration pytest read, and such a result is not stored
- old bytecode when `PYTHONPYCACHEPREFIX` names another folder, or beside an installed file with more than 1 hard link that was edited before the first run
- mypy run by hand 2 times around an edit in the same second; a check that passes only while its own output is absent (`mkdir build`); a program that prints its `PATH`
- a file that another program changes through a shared memory mapping that is still open keeps its time for a while. Such a change is missed while the command runs, sometimes after it too, and in a container whose layers lie on a RAM disk

Also:

- `check` traces by itself, no `strace` is needed: Linux 5.9 or later, x86_64 or aarch64. Where it cannot (an older kernel, a container that forbids `seccomp`, `check` inside of a traced `check`) the result counts, but only a check with `cache = true` or a time, or a preset that reads nothing beside its files and its configuration (`ruff`, `shellcheck`, `nixfmt`, `typos`, ..), is stored; every other command runs each time, and 1 warning, `check doctor` and `--plan` say why
- a traced program gets no rights of another user (`sudo`, `ping` with file capabilities), no `io_uring`, and cannot trace or filter others. A check that needs one of these is run once more without a trace and that result counts, not stored; it is remembered and runs without a trace for 1, 2, 4, 8, then 16 runs before it is traced again; `check --force <name>` traces it at once. A check whose program asks for `io_uring` (node) runs 2 times, traced and without a trace, each time it has to run. The same result both times is stored, and every file of the repository counts as its input, because the traced run may read less; a file outside of it that is read only with `io_uring` is not seen. Another result only without a trace counts, is not stored, and says so
- what a command leaves running is ended after it and named: `left running: postgres (pid 4711), ended`. What ends by itself within 100 ms, and the helpers of `multiprocessing` in Python, are not named. A daemon that made its own session is found only when the check is traced
- a trace costs about 2 ms per process a check starts, up to 4 times the time of a parallel `make` of tiny files and up to 10 times that of a program that only opens or looks at files; it does not see permission bits other than execute, nor extended attributes. A port or socket where nobody listened is asked again before the result is reused. A check that reaches its time limit while traced runs once more without a trace, unless it just waited. A failed check that the trace slowed by more than about 2 s says so
- a traced command: a file counts by its content and its execute bit, also one the command only looked at, never by its time. A script that walks the tree looks at every file, so each edit runs it again: `-v` and `--plan` then say `README.md changed, only looked at` and the `input` that counts only what it read, ready to paste. What a script sources or starts is not named by the command: name it in such an `input`. A folder that was only looked at counts for being there, one that was listed for the names in it. `.git` counts for being there when a command looks at it; one that reads the state in it or lists it (`git status`, `pre-commit`, `dart analyze`) runs again after every edit and commit, also when the git folder has another name (`.bare`, `--separate-git-dir`) or is reached through a link; `input = ["!.git"]` ends that. `-v` and `--plan` then say `state of git changed`, with the changed file where it is known
- a traced command: a file it only writes is no input, also one named in its words (`pytest --junitxml=report.xml`). One that lay there before, was at most looked at and is then written anew (a report, `.coverage`) counts as the run left it: taken away or edited by hand, the command runs again. One git tracks stays an input. The caches of pytest and mypy, wherever they lie (known by the `CACHEDIR.TAG` they write), and the `status.json` of the HTML report of coverage are no input; other files beside them in the same folder are. An environment in `.tox` or `.nox` counts as the run left it, a package put into it later runs the command again; with `--cov-append` the old measurement is one, and the result is not stored
- a traced command: a pass is not stored when a folder the command looked at was made or moved in by another program during the run. A file that cannot be read but was looked at counts by its size, mode and times
- a traced command: each file not known yet is read whole, whatever its size: a 10 GB disk image that a command only looks at costs about 4 s in every run that finds it with a new time. A file younger than 3 minutes (longer where `dirty_expire_centisecs` or `dirty_writeback_centisecs` of the kernel are set high), on a RAM disk (`tmpfs`) or on a network file system is read in every run
- a trace is a record, no protection: a program that rewrites the text of a path, or changes the working folder, in one thread while another thread opens a file can hide that file
- `--fix`: an edit made by an editor in the same microseconds can be lost; extended attributes of a repaired file are lost
- a commit hook lists the index a last time right before it ends, and refuses the commit when it is no longer the judged one; a `git add` in the 2 to 20 ms between that and git reading the index is committed unjudged
- cache folder deleted right after a SIGKILL inside `--fix`: drafts stay beside the files, delete `.check-<digits>-*`
- a waiting run suspended with ctrl+z holds the others back until `fg`
- after SIGKILL of `check`, a traced tool is ended too, one that is not traced goes on to its end

## License

GPL-3.0-only. Built on [cli-core](https://github.com/Alexdelia/cli-core).
