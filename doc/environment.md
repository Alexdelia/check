# Environment of a check

A check finds what the same command finds in your terminal. In a hook, and in a commit made by an editor, a program the short `PATH` has itself is taken from there, and only a missing one from the last run in a terminal: an environment of the project or `[shell]` pins the version. It gets these variables of the caller and no other; one it needs beside them goes in `pass_env`. A check that fails and names a withheld one, such as `DISPLAY` or `DBUS_SESSION_BUS_ADDRESS`, is told so.

| variables | given to |
|---|---|
| `HOME`, `USER`, `LOGNAME`, `XDG_CACHE_HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, `XDG_RUNTIME_DIR`, `SSL_CERT_FILE`, `NIX_SSL_CERT_FILE`, `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`, `GIT_CONFIG_NOSYSTEM` | every check |
| `*_HOME`, `*_ROOT`, `*_CACHE`, `*_CACHE_DIR`, `*_DATA_DIR`, `*_INSTALL_DIR` that name a folder (`CARGO_HOME`, `PUB_CACHE`, `JAVA_HOME`) | every check |
| `UV_*`, `POETRY_*`, `PIPENV_*`, `PDM_*`, `HATCH_*`, `TOX_*`, `NOX_*` | the check that starts the tool |
| `VIRTUAL_ENV` and `UV_PROJECT_ENVIRONMENT`, or `CONDA_PREFIX`, `CONDA_DEFAULT_ENV` and what names a folder below the prefix | tests, own commands, checks that import the packages of the project |
| compilers (`CC`, `RUSTFLAGS`, ..), without a dev shell | every check |
| `NIX_CONFIG`, `NIX_PATH`, .. | checks that run nix |
| proxies, `SSH_AUTH_SOCK`; the only ones a result does not depend on | `network = true`, and checks that run nix |
| `GIT_OPTIONAL_LOCKS=0`, set by `check`: `git status` then leaves the index as it is | every check |
| the state of a git command, `CHECK_*` | none, not even with `pass_env` |

`env` wins over all of them, the dev shell over the caller. `HOME` is yours; when it is not set, the one of `/etc/passwd`; when it cannot be written, an empty private folder, and `check doctor` says so. `env = { HOME = "{tmp}" }` asks for a private one.

The environment of a Python project does not have to be active. The first one found counts, from the folder of the check up to the root, and its programs go before every other:

1. beside `uv.lock`, the folder `UV_PROJECT_ENVIRONMENT` names
2. `.venv`
3. the only other folder with a `pyvenv.cfg` that git does not track; with several, the active one, else none and 1 warning: activate one, or name it `.venv`. The packages of the ones left out count for tests and own commands: a `Makefile` may name one. Not taken for a check that starts Poetry, Pipenv or PDM, nor beside their lock file
4. then the active one: `VIRTUAL_ENV`, `CONDA_PREFIX`

An active environment that lies beside the one used is told: `venv311 is active, .venv is used`. A check that fails in an environment found by rule 3 names it.

`.fvm/flutter_sdk/bin` is found the same way; its version counts, and so does the one of the Flutter SDK on the `PATH`. `check doctor` has 1 row per kind found. An environment that Poetry, Pipenv or PDM keeps outside of the project, and the ones Hatch, tox and nox make, are used by the tool itself, but the result is not stored; a traced command is, by the packages it read. Without an environment that is found, the same holds for every check but a traced command beside a `poetry.lock`, `Pipfile`, `pdm.lock`, `hatch.toml`, `tox.ini` or `noxfile.py`, or their table in `pyproject.toml`, when the tool is on the `PATH`. `poetry config virtualenvs.in-project true --local` puts the one of Poetry in `.venv`.

Without an environment the packages of the Python on the `PATH` and of your own site folder (`~/.local/lib`) count, behind a pyenv, asdf or mise shim those of every version installed there. A shim that does not show where they lie: the result is not stored. Packages that change while a check runs: `packages of .venv changed during the run: result not stored`. A traced command is judged again then.

A commit that differs from the worktree is judged in a copy of what the commit holds. Beside that the copy has:

- the environments of the worktree (`.venv`, ..), in place, so the packages are there without an install. An editable install leads to the code of the commit: its path files and finders are moved for the copy, in front of the ones of the environment
- a file git ignores that the check used in an earlier run, or that a command or `input` names. A first run that fails and asked for one is run again with it, and the second result counts. 1 warning per check, also beside a stored result: `src/app/lib/x.py is ignored by git, the commit does not hold it`. It is green here and red in each clone. `input` with the path ends the warning for a file that is made on each machine; a `Cargo.lock` or `pubspec.lock` git ignores gives none
- what a command reaches with `../` beside the repository, as a link
- `.dart_tool`, `.mypy_cache`, `.tox` and the `build/test_cache` of Flutter from the last copy; `--force` takes them away
- not: a new file without `git add`. A check that needs it fails

What a traced command does there:

- it used a file of the worktree with another content than the commit: no verdict, `used src/proj/core.py of the worktree, not of the commit`. The line under it gives the way out, usually `env = { PYTHONPATH = "{root}/src" }`
- it writes into the worktree, or into the environment it was given: the write is refused as on a read-only disk, the file stays as it is, and the check ends without a verdict: `tried to change .venv of the worktree: lib/python3.13/site-packages/proj.pth`. Compiled Python (`__pycache__`) is let through. `uv run` gets `UV_NO_SYNC=1`, so it takes the packages as they are
- it cannot be traced (Linux before 5.9, a container without `seccomp`): it runs in the worktree when that is the commit, else there is no verdict: `not judged: test needs .venv, 3 edits are not in the commit, and kernel 5.4 cannot keep them apart`. `git stash push --keep-index --include-untracked`, commit, then `git stash pop`; with a merge in progress the line under the message keeps the merge

Also:

- a command that installs (`pip install`, `uv pip install`, `poetry install`) does not start in a copy
- `uv` is not told of an active environment there, of conda neither
- Hatch names its environments by the path of the project, so it makes 1 more for the copy, in its own folder, and uses it again for later commits
- Poetry and Pipenv with their environment in the home start with an empty one there, so such a check fails until the rest is put aside or the environment is `.venv`
- a run by hand counts for a commit of all or a part of it, when the files it used are the same there

A run by hand in a terminal, and `check hook install`, keep the folders of `PATH`, the folders of tools and of the user (`XDG_*`), the certificates and the active environment (its folder, its conda name) in `terminal.json` of the cache folder, no other variable. A run without a terminal, such as the hook of an editor, takes from there what it lacks.
