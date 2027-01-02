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

A commit that differs from the worktree is judged in a copy, and the copy uses the environment of the worktree:

- an own command, or a check that imports the packages of the project, is not judged when that environment holds an editable install of the worktree and a file below the installed folder differs from the commit: it would judge the code of the worktree. An edit elsewhere does not matter. `uv run` as the command itself makes an environment in the copy and needs none of this
  - a new file: `git add` it, or move it away
  - an edit: `git stash store $(git stash create) && git restore :/` keeps the edits in a stash entry and leaves the index and a merge in progress as they are. After the commit `git restore --source=stash :/` brings each file back as it was, also when the same line has a staged and an unstaged edit, and `git stash drop` removes the entry. `git stash push --keep-index` would lose the merge
- a command that installs into that environment, or without one into your site folder or the system (`pip install`, `uv pip install`, `poetry install`) does not start there. One hidden in a `Makefile` or script is seen after it ran: `KO`, with the package that changed and the command that repairs it, and again at the next commit until it is repaired
- Hatch names its environments by the path of the project, so it makes 1 more for the copy, in its own folder, and uses it again for later commits
- `uv` is not told of an active environment there, of conda neither
- Poetry and Pipenv with their environment in the home start with an empty one there, so such a check fails until the rest is put aside or the environment is `.venv`

A run by hand in a terminal, and `check hook install`, keep the folders of `PATH`, the folders of tools and of the user (`XDG_*`), the certificates and the active environment (its folder, its conda name) in `terminal.json` of the cache folder, no other variable. A run without a terminal, such as the hook of an editor, takes from there what it lacks.

## Who stands behind an address

A traced command that connects to an address of this machine (`127.0.0.1`, `::1`, `0.0.0.0`, `::`, a unix socket by path or by abstract name) is asked who listens there, at each connection:

| behind the address | the result |
|---|---|
| a server the run itself started, in any thread or process of it | stored, nothing is told |
| nobody | stored, asked again before it is reused |
| anybody else: a database, a proxy, a tunnel, the DNS of the machine, a server an earlier run left, one of another `check` | not stored: `it used the network, 127.0.0.1:5432` |
| a port the run shares with another program, a socket the caller of `check` opened and handed in | not stored |
| not to be found out: a program in another network namespace, `/proc` that cannot be read, a protocol other than TCP and UDP | not stored |

What the own server reads is traced, and when it asks the outside itself, that is the network. A name of the machine that leads to another address than these (`192.168.1.5`) is the network, also when the own server listens there. `cache = true` stores all of them.

Not seen: a program outside of the run that connects to its server, and one that takes the port of an own server in the instant between its end and a connection, and gives it back before the next call of the client.
Not seen either: the other network namespace of a socket that a program outside of it uses.
