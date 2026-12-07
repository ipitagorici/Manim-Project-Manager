# manimpm — ManimProjects Manager

CLI that manages the shared `ManimProjects/` folder: one `uv` project (venv, deps, Python version, `assets/`, `custom-mobjects/`) holding every manim repo.

```
ManimProjects/
├── .mpm                 # root marker
├── pyproject.toml       # uv project: manim + custom-mobjects (workspace member)
├── .python-version
├── .venv/
├── assets/              # imgs/ fonts/ videos/  (from this repo's assets/)
├── custom-mobjects/     # (from this repo's custom-mobjects/)
└── <repo>/              # cloned with `manimpm clone`
```

## Install

Needs `uv`, `git`, and `gh` (only for `manimpm clone <creator> <repo>`).

```sh
cargo install --git https://github.com/ipitagorici/mpm
# or from a local checkout
cargo install --path .
```

`assets/` and `custom-mobjects/` are embedded in the binary at build time, so **reinstall manimpm after changing them**.

## Usage

| Command | Does |
|---|---|
| `manimpm init [path] [--python 3.13]` | `uv init` + `uv add manim`, copies `assets/` and `custom-mobjects/` (default path `ManimProjects`) |
| `manimpm add <pkg>... [--dev]` | `uv add` in the shared project |
| `manimpm remove <pkg>...` | `uv remove` |
| `manimpm clone <creator> <repo>` | `gh repo clone creator/repo` inside ManimProjects |
| `manimpm clone <link>` | `git clone <link>` inside ManimProjects (`https://…`, `git@…`, `*.git`) |
| `manimpm python <version>` | `uv python pin`, updates `requires-python`, relocks, resyncs |
| `manimpm upgrade [pkg]...` | `uv lock --upgrade[-package]` + `uv sync` |
| `manimpm sync` | `uv sync` |
| `manimpm uv <args>...` | any uv command, run in the root |
| `manimpm list` | git repos in ManimProjects |
| `manimpm doctor` | checks `uv`, `git`, `gh`, `latex`, `dvisvgm` |
| `manimpm doctor --fix [-y] [--dry-run]` | installs LaTeX with the OS package manager (asks first unless `-y`) |

All commands except `init` work from anywhere inside `ManimProjects/` (including repo subfolders), or from its parent.

## LaTeX

manim needs `latex` + `dvisvgm` for `Tex`/`MathTex`. `manimpm init` checks for them and offers to install; `manimpm doctor --fix` does it any time.

| OS | Package manager tried (in order) | Installs |
|---|---|---|
| Windows | `winget`, `choco`, `scoop` | MiKTeX (+ silent package auto-install) |
| macOS | `brew` | `mactex-no-gui` (~4 GB) |
| Linux | `apt`, `dnf`, `pacman` (uses `sudo`) | TeX Live |

No supported manager found → prints the manim install docs link. After installing on Windows/macOS, **open a new terminal** so PATH refreshes.

## Notes

- Cloned repos must **not** contain `pyproject.toml`, `uv.lock` or `.python-version`: `uv run` would pick those up instead of the shared venv. `manimpm clone` warns if they do.
- Repos find assets through their own `manim.cfg` (`assets_dir = ../assets`).
