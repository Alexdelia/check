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
| `check.toml` in the editor: completion, wrong keys | line 1 of the file, `check init` writes it: `#:schema https://raw.githubusercontent.com/Alexdelia/check/main/doc/check.schema.json`; `check schema` prints the schema |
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

[check.module]                           # any command, 1 result for the project
command = ["nix", "build", "--no-link", ".#checks.x86_64-linux.module"]
input = ["*.nix", "flake.lock"]
stage = "push"

[check.format]                           # a formatter that only knows how to write
format = ["treefmt", "--no-cache"]
input = ["treefmt.toml"]
```

| key at the top | meaning |
|---|---|
| `base` | branch or revision the work is compared with, default the main branch of the remote |
| `check` | checks, each a table `[check.<name>]` |
| `exclude` | files no check is given, and folders no `marker` finds; what a tool reads all the same still counts |
| `extend` | setting files read first, this one on top |
| `hook` | what the git hooks do |
| `minimum_version` | oldest `check` that may read this file |
| `preset` | presets used as they are |
| `shell` | where the programs come from |
| `timeout` | time limit of each check, default `"9m"` |
| `hook.fix` | the commit hook repairs formatting and stages it, default `true` |
| `hook.protect` | branches the commit hook refuses a commit on: names, or patterns as in `file` |

| key of a check | meaning |
|---|---|
| `after` | checks that end first |
| `argument` | arguments of a preset, in front of the files |
| `batch` | several files per process, default `false` |
| `cache` | `false`: never stored; or how long a pass is good: `"24h"`, it ends up to a 16th of that time earlier |
| `command` | program and arguments; `{file}`, `{root}`, `{variant}` are replaced |
| `config` | configuration file of a preset |
| `description` | text of `check list` |
| `directory` | folder the command runs in, default the root, or the one a preset finds |
| `enable` | `false`: the check is off |
| `env` | variables that are set; `{root}`, `{tmp}` are replaced |
| `exclude` | files the command is not given, by pattern or `{ regex = ".." }`. One it reads all the same still counts, `input = ["!.."]` ends that |
| `file` | files given to the command, 1 result each. On a preset: these names instead of its own; scripts it finds by their first line stay, below the folders named. `{ regex = ".." }` keeps of them only what matches |
| `finding_exit` | exit codes that mean findings, default all that do not mean passed |
| `fix` | command that repairs what `command` reports |
| `format` | formatter that rewrites the files it is given |
| `hint` | text below a failure |
| `input` | files the command reads; `"recorded"`: traced instead of listed; needed with `file` or `format`, `[]` for none. `"!log/"` never counts, even when read, except the configuration of a preset and a file the command names; alone: every other file counts, a preset keeps its own |
| `lane` | checks of 1 lane never run at the same time |
| `marker` | 1 run per folder that holds a file of this name; `exclude` of the same check takes folders away, and with `parser` and `finding_exit` what is found in them |
| `network` | the result depends on the outside world, `--offline` leaves it out |
| `parser` | how findings are read: a tool, `gcc` for `path:line: text`, `github`, `json`, `sarif`, or `{ pattern = ".." }`; `raw` reads none |
| `pass_env` | variables let through from the caller, by name or pattern |
| `pass_exit` | exit codes that mean passed, default `[0]` |
| `preset` | preset to start from, default the name of the check |
| `program` | other programs whose version matters |
| `slot` | processors a tool with threads of its own takes, default 1; not for a cargo preset, it starts with 4, takes free ones, and 1/4 of them stay free |
| `stage` | `commit`, `push`, `manual`, `message` |
| `target` | what a preset that judges folders is given, instead of its own words; `{file}`: every file of the folder |
| `timeout` | time limit, default the one at the top |
| `variant` | 1 run per list of arguments, all must pass |
| `warning_fails` | a warning is a failure |

| key of 1 preset | preset | meaning |
|---|---|---|
| `ascii` | `commit-message` | only ASCII, default `false` |
| `attribute` | `nix-build` | flake outputs to build, needed |
| `body` | `commit-message` | the message may have a body, default `true` |
| `convention` | `commit-message` | the first line is `type(scope): text` |
| `edition` | `rustfmt` | edition of every file, default the one of its package |
| `ending` | `line-ending` | line end of every file, default the one most lines of it have; `eol` in `.gitattributes` goes first |
| `function` | `coverage` | functions that must be covered, in percent, default 100 |
| `limit` | `commit-message` | letters of the first line, default 100 |
| `limit` | `file-size` | lines of a file, default 300 |
| `limit` | `large-file` | size of a file, default `"1 MiB"` |
| `line` | `coverage` | lines that must be covered, in percent, default 100 |
| `lint` | `clippy` | lint options behind `--`: `["--deny", "clippy::todo"]` |
| `message` | `pattern` | text of a finding |
| `pattern` | `commit-message` | expression the message must match |
| `pattern` | `pattern` | expression no file may match, needed |
| `profile` | `coverage`, `test` | nextest profile |
| `region` | `coverage` | regions that must be covered, in percent, default 100 |
| `scope` | `commit-message` | scopes the convention knows, default every scope |
| `shebang` | `executable` | a file that starts with `#!` must be executable too, default `false` |
| `type` | `commit-message` | types the convention knows, default `build chore ci docs feat fix perf refactor revert style test`; `Feat` is `feat` |

```toml
[check.spelling]
preset = "typos"
file = ["*.md", { regex = '^doc/' }]          # *.md, and below doc/

[check.ruff]
file = [{ regex = '^src/' }]                  # the files of the preset (of a command: all), only below src/
exclude = ["old/", { regex = '_pb2\.pyi?$' }]  # each entry takes away alone
```

`regex` is Python's syntax, searched in the path from the root, as pre-commit does. Every regex of `file` must match. One that takes too long on a path: the file is judged, never repaired, 1 warning.

Without `file` and `input` the whole repository is the input: slower, never wrong. An unknown key is an error with the closest name.

Without `parser` the exit code alone decides. When it is bad, `check` looks in the output for places in files of the repository and shows them like findings. A path that may be two files names both. An error line without a place, or a place without a message, is shown with the end of the output below them. `+3 more in the log` are places it could not match, lines of a log that hold a place, and files only named. A check that passes while its output holds SARIF or GitHub annotations warns and names the `parser` that makes them count.

With `parser = "json"` an object counts when it has a message and a line or a path, or when it says that it failed; one that says it passed does not. A report with findings `check` cannot read is no verdict.

`minimum_version = "0.2.0"`: an older `check` stops there and says so, before it reads anything else. `extend` and `config` take a path relative to the root, or one outside of the repository.

### Built-in checks

They need no program. `yes`: `--fix` and the commit hook repair it.

| preset | `KO` when | `--fix` |
|---|---|---|
| `ascii-only` | a letter is not ASCII | |
| `byte-order-mark` | a file starts with one | yes |
| `commit-message` | the message breaks a rule you set, see [Commit message](#commit-message) | |
| `executable` | the first line of an executable file is no `#!`; with `shebang = true` also the other way round | |
| `file-name` | 2 names differ only in upper and lower case, or Windows refuses a name | |
| `file-size` | too many lines | |
| `final-newline` | the last line does not end, or blank lines follow it | yes |
| `large-file` | a file is too large | |
| `line-ending` | the lines of a file end in 2 ways, or not as `ending` or `.gitattributes` say | yes |
| `link` | a link leads nowhere, or was replaced by a file that holds its target | |
| `merge-conflict` | the markers of a conflict are left | |
| `no-comment` | a comment | |
| `no-lint-suppression`, `no-unsafe` | the code holds one; not what a string or a comment says | |
| `no-node` | a Node.js file | |
| `pattern` | `pattern` matches | |
| `private-key` | a private key | |
| `sorted` | the lines of the files in `file` are not sorted. A comment moves with the line below it, one at the top of a file stays there; a block of a `requirements.txt` moves whole, with its `--hash` lines and comments | yes |
| `syntax` | JSON, TOML or YAML does not parse, or holds a key twice. YAML: several documents and tags of your own pass, `1` and `0x1` are 1 key, keys that are lists or maps are not compared | |
| `trailing-space` | spaces at the end of a line | yes |

A lone carriage return is no line end for `line-ending`. `eol=crlf` in `.gitattributes` only says how to repair: git itself stores such a file with `\n`. Where git converts line ends (`text`, `eol`, `core.autocrlf`), the worktree is judged by what is on the disk, a commit by what git stores. `executable` with `core.fileMode = false` takes the mode from git, as git does.

### Commit message

```toml
preset = ["commit-message"]

[check.commit-message]
convention = "conventional"                # type(scope)!: text
type = ["feat", "fix", "docs"]
scope = ["cli", "api"]                     # without it every scope

[check.gitlint]                            # a command of your own: {file}, or the last word, is the message
command = ["gitlint", "--msg-filename", "{file}"]
stage = "message"
```

- the `commit-msg` hook runs both; a command gets the file git gave the hook and runs once at every commit. It may write the message (a ticket, a `Change-Id`): the commands run one after the other, then `commit-message` judges what they left
- judged is the message git will keep: comment lines and what stands below the scissors line are left out, as `commit.cleanup`, `core.commentChar` and the editor make git do. `git commit --cleanup=..` is not seen: no hook is told
- a message git or GitHub writes passes every rule: `Merge branch '..`, `Merge pull request #..`, `Revert "..`, `Reapply "..`, `fixup! `, `squash! `, `amend! `. `Merge conflicts` written by hand is judged

A check with `enable = false` stays in `check list` and counts as `SKIP`; `--skip` takes its name, `check <name>` refuses it.

`rustfmt` judges the files `cargo fmt --all` formats, each with the edition of its package: every target of the workspace and of its path dependencies, and the modules they name. Left out: a `.rs` file no `mod` leads to, a file git ignores (the modules it names are judged), and a package outside of the workspace. For such a package, add a second check with `preset = "rustfmt"`, `directory = "fuzz"` and `file = ["fuzz/**/*.rs"]`; without `file` it judges the path dependencies of `fuzz` again, mostly the main package. `file = ["*.rs"]` takes every file. Without a `Cargo.toml`, or in a package `cargo fmt` refuses because it has no target, or a target or `mod` without a file, it is every `.rs` file. A file that `ignore` or `format_generated_files` in `rustfmt.toml` leaves out is `OK`, with a `rustfmt` that knows these keys. The `rustfmt.toml` nearest to a file decides, for `ignore` too; `cargo fmt` takes the one nearest to the target. A file that packages of 2 editions share is judged with the newest.

`hadolint`, `statix`, `taplo-format`, `yamlfmt` and `yamllint` start in the outermost folder above a file that holds their configuration, `one/.yamllint` for `one/deep/a.yaml`: relative paths in it count from there. Without one, and when `config`, `argument` or `env` names a configuration or another path of the repository, they start in the root. `directory` decides instead.

A check with `marker` passes although its tool failed when each line of the output is a finding in a file its own `exclude` names, or a sum of them, and the exit code is one of `finding_exit`; 1 warning says how many, each time. Any other line, such as `cannot read src/b.py`, fails; so does a JSON document without a finding, one that lists a file as crashed or not read, a SARIF report that says it is not complete, and a file outside of the repository. `exclude` takes a folder away when it names the folder, or all in it, and gives no file of it back with `!`: `["*.lock"]` takes none. A file given back keeps the nearest folder with the marker, not those further out. The presets `test` and `coverage` take no `marker`: write 1 check per folder, with `directory`. One that takes every folder away is a warning.

A warning of `yamllint` passes: `warning_fails = true`, or `argument = ["--strict"]`, makes it fail.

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
| `attribute` | another dev shell than the default one |
| `command` | starts a program in the environment; not together with `nix` |
| `config` | `true`: the setting is written in nix |
| `input` | more files that count for the dev shell of a flake |
| `nix` | `true`: the dev shell of `flake.nix`; or a file such as `"shell.nix"` |
| `pass_env` | variables of the caller the command needs, beside `HOME`, `PATH`, `XDG_*`, proxies and its own (`MISE_*` for `mise`) |

- `config`: see [Nix](#nix)
- `pass_env`: a check sees them too when the command hands them on. What an active tool keeps for itself (`DIRENV_DIFF`, ..) goes only when it is named in full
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
- each result is stored when it ends: a run that is stopped or out of time loses only what was not judged, its last lines name the failures known so far
- a failure is stored only when a compiler, a linter or a test judged a source: a failed build script, a missing target, a linker or a download is told and tried again next time
- a tool that fails the same way for each of 4 files tried alone is broken: its error is told once, no file is blamed
- a file that failed together with others is judged again once any of them changes
- a Rust file that nothing compiles is `KO`: `compiled by nothing: src/a.rs`, see [doc/verdict.md](doc/verdict.md#a-rust-file-that-nothing-compiles)
- Rust tests: 1 result per test binary, only binaries whose inputs changed run again
- the same work asked twice at the same time runs once, the second waits for it, as long as the first one may take; a run that waits for another one says so after 10 s. A time out of the first is no answer for a run that may wait longer
- which files there are is remembered per worktree and `git` program: `git status` is asked only about names not seen before, and as a whole after an update of `check`, after a change of `.gitignore` or of the git configuration, in a repository with another one inside that is no submodule, and on a file system that is not local (NFS, FUSE). `check --force` asks for everything again, `check doctor` compares both, row `listing`
- results lie in `~/.cache/check` (`XDG_CACHE_HOME`, `CHECK_CACHE_DIR`); without a home that can be written, in the `.git` folder, and the copies of a commit that is judged in the temporary folder (`TMPDIR`, or `/tmp` and `/var/tmp` when that lies in a repository); without both, nothing is stored and 1 warning says so

## Environment of a check

A check finds what the same command finds in your terminal: `HOME`, your git config, the folders of your tools, and the environment of a Python or Flutter project, active or not. `check doctor` tells which one is used. A variable it needs beside them goes in `pass_env`. In a commit that differs from the worktree, a check that would judge the code of the worktree, or change an environment of yours, is not judged.

All rules: [doc/environment.md](doc/environment.md)

## Repair

A check without `--fix` changes no file: a preset switches off what a configuration file asks for (`fix = true` of ruff), and a tool that rewrites `Cargo.lock` works on its own copy.

`--fix` and the commit hook write plain text only:

- not judged by `byte-order-mark`, `final-newline`, `line-ending` and `trailing-space`, never written: a file git holds for `binary`, or for `-text` with a filter (git-lfs), and one whose name or first bytes say PDF, image, archive, ..
- judged, never written: a file with only `-text`, correct it by hand or `exclude` it
- never written: a file with control characters or that is not UTF-8 (UTF-16, Latin-1)
- never written: a file with the git attribute `working-tree-encoding`; the same 4 do not judge it, the other built-in checks judge the text git stores
- a `format` or `fix` command is given only the files that may be written; one that chooses its files itself (clippy, a check by folder) is not held back
- kept: every byte a rule does not speak of, a byte order mark, CR LF line ends, a missing end of the last line, the 2 spaces that break a line in Markdown
- never written: the folders of version control systems (`.git`, `.jj`, `.hg`, `.svn`, ..), at any depth; files that git tracks there are judged
- `final-newline`, `line-ending` and `trailing-space` leave out patches and snapshots (`*.patch`, `*.diff`, `*.snap`, `*.golden`, ..), `trailing-space` also `*.csv` and `*.tsv`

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
- `[hook] protect = ["main", "release/*"]`: `pre-commit` refuses a commit on these branches, also the first one of a repository and the one that ends a stopped merge. It guards commits made by hand: `git merge` that commits by itself, `git cherry-pick`, `git revert`, a rebase, a detached HEAD and `git commit --no-verify` go past it. What holds for all of them is a check at `stage = "push"` that reads `PRE_COMMIT_REMOTE_BRANCH`, or a rule of the server
- `commit-msg` judges the message with the settings of the index
- `pre-push` judges the last commit of each pushed branch; normally everything is stored already
- a check that names them in `pass_env` gets the variables of pre-commit with the same values: `PRE_COMMIT_REMOTE_NAME`, `PRE_COMMIT_REMOTE_URL`, `PRE_COMMIT_REMOTE_BRANCH`, `PRE_COMMIT_LOCAL_BRANCH`, `PRE_COMMIT_FROM_REF`, `PRE_COMMIT_TO_REF` in `pre-push`, `PRE_COMMIT_COMMIT_MSG_FILENAME` in `commit-msg`. Elsewhere they are not set, and a warning says so
- a check that gets one of `pre-push` judges each pushed branch alone, also when no file differs. `PRE_COMMIT_FROM_REF` is the commit the remote has, for a new branch the parent of its first new commit; it and `PRE_COMMIT_TO_REF` are not set when everything up to the first commit is new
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

Not seen, so a stored result can be too old. `check audit <name>` finds most of them, `input` closes them:

- a file read by a custom command outside of its `input`
- in the home, a configuration file of a tool `check` does not know, and what a git `include.path` leads to; the content of a folder of a tool (`PUB_CACHE`). The global version of pyenv, rbenv, asdf, mise, nvm, fvm and rustup is seen, the one of another version manager is not
- a file edited by hand in an installed Python package; the source of an editable install outside of the repository
- Hatch, tox or nox behind a `Makefile` or script beside a `.venv`: the packages they use are not compared
- a Rust test that starts Python in a commit hook: an editable install shows it the code of the worktree
- a file named only by a variable, or inside a shell string
- a script or program behind the script a command names: what it starts, and the git history it reads; the word `git` in a `Makefile`, `justfile`, `Rakefile`, `package.json` that the command runs is seen
- a dev shell that reads its flake as a whole: a bare `./.`, `self.rev`, `readDir ./.`; `[shell] input` closes it, and `--force` builds the shell again. A path joined to `self` or `./.` is seen; one joined to a value that is not understood takes every file, so the shell is built again after each edit: `[shell] input` closes that too
- a file that changes what `[shell] command` gives and that `check` does not count: it counts `.envrc`, `mise.toml`, `pyproject.toml`, .., every lock file (`poetry.lock`, `Pipfile.lock`, `*-lock.json`, ..) but `Cargo.lock` and `pubspec.lock`, `requirements*.txt`, and the files they name by path. Not seen: one found by a loop, one in the home, one git ignores, the own file of a tool `check` does not know. `check --full` after such a change
- a Rust test that reads files or starts programs of a package it does not depend on; every document of the repository (`*.md`, `LICENSE`, `check.toml`, ..) is an input of every test, and of the doctests once a package holds one
- a Rust test that reads the text of a compiled source of another package: an edit that leaves its own binary the same, a comment, does not run it again
- a proc macro that reads files outside of the package it is used in, without telling cargo
- a tool behind a mise, asdf or volta shim, or rebuilt under the same version
- files ignored by git (`.env`, generated code) and files outside of the repository; a build of a cargo preset that reads one is not stored and names it, a path dependency outside of the repository is compared, with its own path dependencies and workspace

Also:

- `check` traces by itself, no `strace` is needed: Linux 5.9 or later, x86_64 or aarch64. Where it cannot (an older kernel, a container that forbids `seccomp`, `check` inside of a traced `check`) the result counts, a check with `input = "recorded"` is not stored, and 1 warning, `check doctor` and `--plan` say why
- a traced program gets no rights of another user (`sudo`, `ping` with file capabilities), no `io_uring`, and cannot trace or filter others. A check that needs one of these is run once more without a trace and that result counts, not stored; it is remembered and runs without a trace for 1, 2, 4, 8, then 16 runs before it is traced again; `check --force <name>` traces it at once. A check whose program asks for `io_uring` (node) runs 2 times, traced and without a trace, each time it has to run. The same result both times is stored, and every file of the repository counts as its input, because the traced run may read less; a file outside of it that is read only with `io_uring` is not seen. Another result only without a trace counts, is not stored, and says so. A listed `input` runs such a check once
- what a command leaves running is ended after it and named: `left running: postgres (pid 4711), ended`. What ends by itself within 100 ms, and the helpers of `multiprocessing` in Python, are not named. A daemon that made its own session is found only when the check is traced
- `input = "recorded"` costs about 2 ms per process a check starts, up to 4 times the time of a parallel `make` of tiny files and up to 10 times that of a program that only opens or looks at files; it does not see permission bits other than execute, nor extended attributes. A check that reached for a port or socket where nobody listened is not stored. A check that reaches its time limit while traced runs once more without a trace, unless it just waited. A failed check that the trace slowed by more than about 2 s says so: a listed `input` runs it without a trace
- `input = "recorded"`: a file counts by its content and its execute bit, also one the command only looked at, never by its time. A folder that was only looked at counts for being there, one that was listed for the names in it. `.git` counts for being there when a command looks at it; one that reads the state in it or lists it is not stored, also when the git folder has another name (`.bare`, `--separate-git-dir`) or is reached through a link
- `input = "recorded"`: a pass is not stored when a folder the command looked at was made or moved in by another program during the run. A file that cannot be read but was looked at counts by its size, mode and times
- `input = "recorded"` reads each file it does not know yet whole, whatever its size: a 10 GB disk image that a command only looks at costs about 4 s in every run that finds it with a new time. A file younger than 3 minutes (longer where `dirty_expire_centisecs` or `dirty_writeback_centisecs` of the kernel are set high), on a RAM disk (`tmpfs`) or on a network file system is read in every run
- `input = "recorded"`: a file that another program changes through a shared memory mapping keeps its time for a while. Such a change is missed while the command runs, and in a container whose layers lie on a RAM disk
- `input = "recorded"` is a record, no protection: a program that rewrites the text of a path, or changes the working folder, in one thread while another thread opens a file can hide that file
- `--fix`: an edit made by an editor in the same microseconds can be lost; extended attributes of a repaired file are lost
- a commit hook lists the index a last time right before it ends, and refuses the commit when it is no longer the judged one; a `git add` in the 2 to 20 ms between that and git reading the index is committed unjudged
- cache folder deleted right after a SIGKILL inside `--fix`: drafts stay beside the files, delete `.check-<digits>-*`
- a waiting run suspended with ctrl+z holds the others back until `fg`
- after SIGKILL of `check`, a traced tool is ended too, one that is not traced goes on to its end

## License

GPL-3.0-only. Built on [cli-core](https://github.com/Alexdelia/cli-core).
