use crate::util::{find_root, is_link, run, MARKER};
use anyhow::{bail, Context, Result};
use include_dir::{include_dir, Dir};
use std::fs;
use std::path::Path;

// Embedded in the binary so `cargo install` works without the repo around.
static ASSETS: Dir = include_dir!("$CARGO_MANIFEST_DIR/assets");
static CUSTOM_MOBJECTS: Dir = include_dir!("$CARGO_MANIFEST_DIR/custom-mobjects");

const MOBJECTS_DIR: &str = "custom-mobjects";

pub fn init(path: &str, python: &str) -> Result<()> {
    if let Ok(existing) = find_root() {
        bail!("already inside a ManimProjects folder ({})", existing.display());
    }
    let root = Path::new(path);
    if root.join(MARKER).exists() {
        bail!("`{}` is already a ManimProjects folder", root.display());
    }
    if root.exists() && fs::read_dir(root)?.next().is_some() {
        bail!("`{}` exists and is not empty", root.display());
    }
    let parent = Path::new(".");

    // uv project: bare (only pyproject.toml), standalone, pinned python, no git repo.
    run(
        "uv",
        &[
            "init", "--bare", "--no-workspace", "--vcs", "none",
            "--pin-python", "--python", python, path,
        ],
        parent,
    )?;
    fs::write(
        root.join(MARKER),
        "ManimProjects root, managed by mpm. Do not delete.\n",
    )?;

    // Shared files: assets + custom mobjects.
    extract(&ASSETS, &root.join("assets"))?;
    extract(&CUSTOM_MOBJECTS, &root.join(MOBJECTS_DIR))?;
    println!("Copied assets/ and {MOBJECTS_DIR}/");

    // custom-mobjects goes in as uv workspace member (uv does it for local subdirs).
    run("uv", &["add", "manim", &format!("./{MOBJECTS_DIR}")], root)?;

    println!(
        "\nDone. Next:\n  cd {}\n  manimpm clone <creator> <repo>",
        root.display()
    );
    crate::doctor::offer_latex();
    Ok(())
}

fn extract(dir: &Dir, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?; // include_dir needs the base dir to exist
    dir.extract(dest)
        .with_context(|| format!("cannot extract into {}", dest.display()))
}

pub fn add(packages: &[String], dev: bool) -> Result<()> {
    let root = find_root()?;
    let mut args = vec!["add"];
    if dev {
        args.push("--dev");
    }
    args.extend(packages.iter().map(String::as_str));
    run("uv", &args, &root)
}

pub fn remove(packages: &[String]) -> Result<()> {
    let root = find_root()?;
    let mut args = vec!["remove"];
    args.extend(packages.iter().map(String::as_str));
    run("uv", &args, &root)
}

pub fn clone(target: &str, repo: Option<&str>) -> Result<()> {
    let root = find_root()?;
    match (is_link(target), repo) {
        // link -> plain git
        (true, None) => run("git", &["clone", target], &root)?,
        (true, Some(_)) => bail!("pass either a link or `<creator> <repo>`, not both"),
        // creator + repo -> gh
        (false, Some(repo)) => {
            let slug = format!("{target}/{repo}");
            run("gh", &["repo", "clone", &slug], &root)?;
        }
        // creator/repo shortcut -> gh
        (false, None) if target.matches('/').count() == 1 => {
            run("gh", &["repo", "clone", target], &root)?
        }
        (false, None) => bail!("usage: manimpm clone <creator> <repo>  |  manimpm clone <link>"),
    }
    warn_python_files(&root)
}

/// A cloned repo with its own pyproject/uv.lock would make `uv run` use a
/// separate venv instead of the shared one. Warn about it.
fn warn_python_files(root: &Path) -> Result<()> {
    for entry in fs::read_dir(root)? {
        let p = entry?.path();
        if !p.is_dir() || p.file_name().is_some_and(|n| n == MOBJECTS_DIR) {
            continue;
        }
        let bad: Vec<_> = ["pyproject.toml", "uv.lock", ".python-version"]
            .into_iter()
            .filter(|f| p.join(f).exists())
            .collect();
        if !bad.is_empty() {
            eprintln!(
                "warning: {} contains {}. `uv run` inside it will NOT use the shared venv. \
                 Delete those files.",
                p.display(),
                bad.join(", ")
            );
        }
    }
    Ok(())
}

pub fn python(version: &str) -> Result<()> {
    let root = find_root()?;
    let minor = major_minor(version)?;

    // keep requires-python consistent with the pin, in root and workspace member
    set_requires_python(&root.join("pyproject.toml"), &minor)?;
    let member = root.join(MOBJECTS_DIR).join("pyproject.toml");
    if member.is_file() {
        set_requires_python(&member, &minor)?;
    }

    run("uv", &["python", "pin", version], &root)?;

    // uv rebuilds the venv when the pinned interpreter changes
    run("uv", &["lock", "--upgrade"], &root)?;
    run("uv", &["sync"], &root)
}

fn set_requires_python(pyproject: &Path, minor: &str) -> Result<()> {
    let text = fs::read_to_string(pyproject)?;
    let new_line = format!("requires-python = \">={minor}\"");
    let mut replaced = false;
    let out: Vec<String> = text
        .lines()
        .map(|l| {
            if l.trim_start().starts_with("requires-python") {
                replaced = true;
                new_line.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !replaced {
        bail!("no `requires-python` in {}", pyproject.display());
    }
    fs::write(pyproject, out.join("\n") + "\n")?;
    Ok(())
}

fn major_minor(v: &str) -> Result<String> {
    let mut it = v.split('.');
    match (it.next(), it.next()) {
        (Some(a), Some(b)) if a.parse::<u32>().is_ok() && b.parse::<u32>().is_ok() => {
            Ok(format!("{a}.{b}"))
        }
        _ => bail!("version must look like 3.13 or 3.13.1, got `{v}`"),
    }
}

pub fn upgrade(packages: &[String]) -> Result<()> {
    let root = find_root()?;
    if packages.is_empty() {
        run("uv", &["lock", "--upgrade"], &root)?;
    } else {
        let mut args = vec!["lock"];
        for p in packages {
            args.push("--upgrade-package");
            args.push(p);
        }
        run("uv", &args, &root)?;
    }
    run("uv", &["sync"], &root)
}

pub fn sync() -> Result<()> {
    run("uv", &["sync"], &find_root()?)
}

pub fn uv_passthrough(args: &[String]) -> Result<()> {
    let root = find_root()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    run("uv", &args, &root)
}

pub fn list() -> Result<()> {
    let root = find_root()?;
    let mut names: Vec<String> = fs::read_dir(&root)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join(".git").exists())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    if names.is_empty() {
        println!("No repos in {}. Use `manimpm clone`.", root.display());
    }
    for n in names {
        println!("{n}");
    }
    Ok(())
}
