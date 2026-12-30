# Environment of a check

A check finds what the same command finds in your terminal. In a hook, and in a commit made by an editor, a program the short `PATH` has itself is taken from there, and only a missing one from the last run in a terminal: an environment of the project or `[shell]` pins the version. It gets these variables of the caller and no other; one it needs beside them goes in `pass_env`.

| variables | given to |
|---|---|
| `HOME`, `USER`, `LOGNAME`, `XDG_CACHE_HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, `SSL_CERT_FILE`, `NIX_SSL_CERT_FILE`, `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`, `GIT_CONFIG_NOSYSTEM` | every check |
| `*_HOME`, `*_ROOT`, `*_CACHE`, `*_CACHE_DIR`, `*_DATA_DIR`, `*_INSTALL_DIR` that name a folder (`CARGO_HOME`, `PUB_CACHE`, `JAVA_HOME`) | every check |
| `UV_*`, `POETRY_*`, `PIPENV_*`, `PDM_*`, `HATCH_*`, `TOX_*`, `NOX_*` | the check that starts the tool |
| `VIRTUAL_ENV` and `UV_PROJECT_ENVIRONMENT`, or `CONDA_PREFIX`, `CONDA_DEFAULT_ENV` and what names a folder below the prefix | tests, own commands, checks that import the packages of the project |
| compilers (`CC`, `RUSTFLAGS`, ..), without a dev shell | every check |
| `NIX_CONFIG`, `NIX_PATH`, .. | checks that run nix |
| proxies, `SSH_AUTH_SOCK`; the only ones a result does not depend on | `network = true`, and checks that run nix |
| the state of a git command, `CHECK_*` | none, not even with `pass_env` |

`env` wins over all of them, the dev shell over the caller. `HOME` is yours; when it is not set, the one of `/etc/passwd`; when it cannot be written, an empty private folder, and `check doctor` says so. `env = { HOME = "{tmp}" }` asks for a private one.

The environment of a Python project does not have to be active. The first one found counts, from the folder of the check up to the root, and its programs go before every other:

1. beside `uv.lock`, the folder `UV_PROJECT_ENVIRONMENT` names
2. `.venv`
3. the only other folder with a `pyvenv.cfg` that git does not track; with several, the active one, else none and 1 warning: activate one, or name it `.venv`. Not taken for a check that starts Poetry, Pipenv or PDM, nor beside their lock file
4. then the active one: `VIRTUAL_ENV`, `CONDA_PREFIX`

An active environment that lies beside the one used is told: `venv311 is active, .venv is used`. A check that fails in an environment found by rule 3 names it.

`.fvm/flutter_sdk/bin` is found the same way. `check doctor` has 1 row per kind found. An environment that Poetry, Pipenv or PDM keeps outside of the project, and the ones Hatch, tox and nox make, are used by the tool itself, but the result is not stored. Without an environment that is found, the same holds for every own command beside a `poetry.lock`, `Pipfile`, `pdm.lock`, `hatch.toml`, `tox.ini` or `noxfile.py`, or their table in `pyproject.toml`, when the tool is on the `PATH`. `poetry config virtualenvs.in-project true --local` puts the one of Poetry in `.venv`.

A commit that differs from the worktree is judged in a copy, and the copy uses the environment of the worktree:

- an own command, or a check that imports the packages of the project, is not judged when that environment holds an editable install of the worktree: it would judge the code of the worktree. `git stash push --keep-index --include-untracked` puts the rest aside, `git stash pop` brings it back. `uv run` as the command itself makes an environment in the copy and needs none of this
- a command that installs into that environment (`pip install`, `poetry install`) does not start there. One hidden in a `Makefile` or script is seen after it ran: `KO`, with the package that changed and the command that repairs it
- Poetry and Pipenv with their environment in the home start with an empty one there, so such a check fails until the rest is put aside or the environment is `.venv`

A run by hand in a terminal, and `check hook install`, keep the folders of `PATH`, the folders of tools, the certificates and the active environment (its folder, its conda name) in `terminal.json` of the cache folder, no other variable. A run without a terminal, such as the hook of an editor, takes from there what it lacks.
