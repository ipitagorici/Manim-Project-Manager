# mpm — ManimProjects Manager

CLI that manages the shared `ManimProjects/` folder: one `uv` project (venv, deps, Python version, `assets/`, `custom-mobjects/`) holding every manim repo.

```
ManimProjects/
├── .mpm                 # root marker
├── pyproject.toml       # uv project: manim + custom-mobjects (workspace member)
├── .python-version
├── .venv/
├── assets/              # imgs/ fonts/ videos/  (from this repo's assets/)
├── custom-mobjects/     # (from this repo's custom-mobjects/)
└── <repo>/              # cloned with `mpm clone`
```

## Install

Needs `uv`, `git`, and `gh` (only for `mpm clone <creator> <repo>`).

```sh
cargo install --git https://github.com/ipitagorici/mpm
# or from a local checkout
cargo install --path .
```

`assets/` and `custom-mobjects/` are embedded in the binary at build time, so **reinstall mpm after changing them**.

## Usage

| Command | Does |
|---|---|
| `mpm init [path] [--python 3.13]` | `uv init` + `uv add manim`, copies `assets/` and `custom-mobjects/` (default path `ManimProjects`) |
| `mpm add <pkg>... [--dev]` | `uv add` in the shared project |
| `mpm remove <pkg>...` | `uv remove` |
| `mpm clone <creator> <repo>` | `gh repo clone creator/repo` inside ManimProjects |
| `mpm clone <link>` | `git clone <link>` inside ManimProjects (`https://…`, `git@…`, `*.git`) |
| `mpm python <version>` | `uv python pin`, updates `requires-python`, relocks, resyncs |
| `mpm upgrade [pkg]...` | `uv lock --upgrade[-package]` + `uv sync` |
| `mpm sync` | `uv sync` |
| `mpm uv <args>...` | any uv command, run in the root |
| `mpm list` | git repos in ManimProjects |
| `mpm doctor` | checks `uv`, `git`, `gh`, `latex`, `dvisvgm` |
| `mpm doctor --fix [-y] [--dry-run]` | installs LaTeX with the OS package manager (asks first unless `-y`) |

All commands except `init` work from anywhere inside `ManimProjects/` (including repo subfolders), or from its parent.

## LaTeX

manim needs `latex` + `dvisvgm` for `Tex`/`MathTex`. `mpm init` checks for them and offers to install; `mpm doctor --fix` does it any time.

| OS | Package manager tried (in order) | Installs |
|---|---|---|
| Windows | `winget`, `choco`, `scoop` | MiKTeX (+ silent package auto-install) |
| macOS | `brew` | `mactex-no-gui` (~4 GB) |
| Linux | `apt`, `dnf`, `pacman` (uses `sudo`) | TeX Live |

No supported manager found → prints the manim install docs link. After installing on Windows/macOS, **open a new terminal** so PATH refreshes.

## Notes

- Cloned repos must **not** contain `pyproject.toml`, `uv.lock` or `.python-version`: `uv run` would pick those up instead of the shared venv. `mpm clone` warns if they do.
- Repos find assets through their own `manim.cfg` (`assets_dir = ../assets`).
