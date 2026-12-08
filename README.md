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
| `manimpm new <name> [--github <owner>] [--public] [--template <link\|creator/repo>]` | new repo from the template (default `ipitagorici/manimations-repo-template`) inside ManimProjects: fresh git history, standard applied, initial commit. `--github` also creates the remote (private unless `--public`) with `gh` and pushes |
| `manimpm fix [repo] [--dry-run] [--force]` | brings an existing repo to the standard (see below) |
| `manimpm render [--repo <name>] [manimw args]` | runs the repo's `manimw.py` via `uv run` in the shared env. No args = compile everything (`-a`). e.g. `manimpm render src/First.py -q l`. Use `manimpm render -- -h` for manimw help |
| `manimpm show [filter] [--repo <name>] [--list] [--player <program>] [--separate [-y]]` | lists rendered videos in the repo's `exports/` (`.mp4 .mov .webm .mkv .gif`, sections included) and plays them **in one window**: writes a playlist (`.m3u`) in the temp folder and opens it with the default app. Needs a default app that handles `.m3u` (VLC, MPC-HC, ...). `--player <program>` starts that program with all videos as arguments (e.g. VLC path). `--separate` = one window per video (asks first above 5, `-y` skips). `filter` = text in the path. Stills (`.png`) are ignored |
| `manimpm python <version>` | `uv python pin`, updates `requires-python`, relocks, resyncs |
| `manimpm upgrade [pkg]...` | `uv lock --upgrade[-package]` + `uv sync` |
| `manimpm sync` | `uv sync` |
| `manimpm uv <args>...` | any uv command, run in the root |
| `manimpm list` | git repos in ManimProjects |
| `manimpm doctor` | checks `uv`, `git`, `gh`, `latex`, `dvisvgm` |
| `manimpm doctor --fix [-y] [--dry-run]` | installs LaTeX with the OS package manager (asks first unless `-y`) |

All commands except `init` work from anywhere inside `ManimProjects/` (including repo subfolders), or from its parent.

## `manimpm fix`

Run inside the repo (or pass its folder name). Start with `--dry-run` to see the plan. Needs a clean git tree unless `--force`.

1. Moves the repo's own `pyproject.toml` dependencies into the shared env (`uv add`; `manim` and `custom-mobjects` skipped). If that fails nothing is deleted.
2. Deletes repo-local `pyproject.toml`, `uv.lock`, `.python-version`, `.venv` (they make `uv run` ignore the shared venv).
3. Moves the repo's `assets/` into `ManimProjects/assets/`. Identical files are merged; if a different file with the same name exists both are kept and the repo's `assets/` is not deleted.
4. Creates `manim.cfg` or adds `assets_dir = ../assets` to it.
5. Rewrites `"assets/imgs/x.png"` → `"imgs/x.png"` in `.py` files.

Not automatic (warned): a repo-local `custom-mobjects/` (merge by hand), and optional/dev dependency groups from the old `pyproject.toml` (use `manimpm add`).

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
